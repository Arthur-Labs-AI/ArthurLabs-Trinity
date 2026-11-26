use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Manager, State};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};
use uuid::Uuid;

use crate::runtime::RuntimeHandle;

const MODE: &str = "engineering-v2";
const MAX_PROMPT: u64 = 256 * 1024;
const MAX_RESPONSE: u64 = 2 * 1024 * 1024;
static STUDIO: Mutex<()> = Mutex::new(());

type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    node_path: String,
    cli_path: String,
    #[serde(default)]
    projects_root: String,
    #[serde(default)]
    workspace: String,
    prompt_path: String,
}

#[derive(Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Request {
    Load,
    Submit {
        config: Config,
    },
    Retry,
    Refresh,
    Cancel,
    Respond {
        action_id: String,
        revision: String,
        choice_id: String,
    },
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Run {
    id: Uuid,
    mode: String,
    config: Config,
    submitted_at: String,
    workspace_id: String,
    task_id: Option<String>,
    session_id: Option<String>,
    snapshot: Option<Value>,
    error: Option<String>,
    #[serde(default)]
    rejected: bool,
    #[serde(default)]
    workspace_missing: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Studio {
    defaults: Config,
    latest_export: Option<String>,
    run: Option<Run>,
}

fn disk_error(_: impl std::fmt::Debug) -> String {
    "Arthur couldn't read or save the local Studio data.".into()
}

fn project_folder(data: &Path, project_id: &str) -> Result<PathBuf> {
    let id = Uuid::parse_str(project_id).map_err(|_| "Invalid Studio project.".to_string())?;
    Ok(data.join("nexus-studio").join(id.to_string()))
}

fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension(format!("{}.tmp", Uuid::new_v4()));
    let result = (|| {
        let mut file = OpenOptions::new().create_new(true).write(true).open(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

pub(super) fn remember_export(data: &Path, project_id: &str, path: &Path) -> Result<()> {
    let folder = project_folder(data, project_id)?;
    fs::create_dir_all(&folder).map_err(disk_error)?;
    atomic_write(
        &folder.join("latest-export"),
        path.to_string_lossy().as_bytes(),
    )
    .map_err(disk_error)
}

fn read_optional(path: &Path) -> Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(disk_error(error)),
    }
}

fn persist(folder: &Path, run: &Run) -> Result<()> {
    let bytes = serde_json::to_vec(run).map_err(disk_error)?;
    atomic_write(&folder.join(format!("{}.json", run.id)), &bytes).map_err(disk_error)
}

struct CliError {
    message: String,
    code: Option<String>,
    task_id: Option<String>,
}

impl From<String> for CliError {
    fn from(message: String) -> Self {
        Self {
            message,
            code: None,
            task_id: None,
        }
    }
}

impl From<&str> for CliError {
    fn from(message: &str) -> Self {
        message.to_owned().into()
    }
}

impl From<CliError> for String {
    fn from(error: CliError) -> Self {
        error.message
    }
}

fn call(
    config: &Config,
    args: &[&str],
    valid_exit_codes: &[i32],
) -> std::result::Result<Value, CliError> {
    let mut child = Command::new(&config.node_path)
        .arg("--")
        .arg(&config.cli_path)
        .args(args)
        .arg("--json")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Couldn't launch Nexus. Check the Node and CLI paths.".to_string())?;
    let stdout = child.stdout.take().expect("stdout is piped");
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout.take(MAX_RESPONSE + 1).read_to_end(&mut bytes)?;
        Ok::<_, io::Error>(bytes)
    });
    let timeout = if args.starts_with(&["host", "start"]) {
        90
    } else {
        25
    };
    let deadline = Instant::now() + Duration::from_secs(timeout);
    let exit = loop {
        match child.try_wait() {
            Ok(Some(exit)) if reader.is_finished() => break exit,
            Ok(_) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(25)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Nexus CLI did not return a response in time.".into());
            }
        }
    };
    let bytes = reader.join().map_err(disk_error)?.map_err(disk_error)?;
    if bytes.len() as u64 > MAX_RESPONSE {
        return Err("Nexus returned a response larger than Arthur can display.".into());
    }
    let envelope: Value = serde_json::from_slice(&bytes)
        .map_err(|_| "Nexus returned an unreadable CLI response.".to_string())?;
    if envelope["schemaVersion"] != 1 {
        return Err("This Nexus CLI uses an unsupported response schema.".into());
    }
    if envelope["ok"] != true {
        let code = envelope["error"]["code"].as_str().filter(|code| {
            !code.is_empty()
                && code.len() <= 64
                && code.bytes().all(|ch| ch.is_ascii_uppercase() || ch == b'_')
        });
        let message = match code {
            Some("HOST_UNAVAILABLE" | "HOST_NOT_READY") => {
                "Nexus host is unavailable. Start it in Engineering v2 and try again.".into()
            }
            Some("STALE_ACTION") => {
                "Nexus updated this action. Refresh to see the current choices.".into()
            }
            Some("USAGE") => {
                "Nexus rejected the input. Check the Git workspace and Markdown file.".into()
            }
            Some(code) => format!("Nexus returned {code}."),
            None => "Nexus couldn't complete the request.".into(),
        };
        return Err(CliError {
            message,
            code: code.map(str::to_owned),
            task_id: envelope
                .pointer("/error/details/taskId")
                .and_then(Value::as_str)
                .map(str::to_owned),
        });
    }
    if !exit
        .code()
        .is_some_and(|code| valid_exit_codes.contains(&code))
    {
        return Err("Nexus CLI exited unexpectedly.".into());
    }
    if !envelope["data"].is_object() {
        return Err("Nexus returned no task data.".into());
    }
    Ok(envelope["data"].clone())
}

fn validate_config(config: &Config) -> Result<()> {
    for (value, name) in [
        (&config.node_path, "Node executable"),
        (&config.cli_path, "Nexus CLI script"),
    ] {
        let path = Path::new(value);
        if !path.is_absolute() || !path.is_file() {
            return Err(format!("Enter an absolute path to an existing {name}."));
        }
    }
    Ok(())
}

fn prepare_workspace(home: &Path, root: &str, project_id: &str, name: &str) -> Result<PathBuf> {
    let path = Path::new(root.trim());
    let parent = if path.is_absolute() {
        path.to_path_buf()
    } else if let Ok(relative) = path.strip_prefix("~") {
        home.join(relative)
    } else if matches!(
        path.components().next(),
        Some(std::path::Component::Normal(_))
    ) && path.components().count() == 1
    {
        home.join(path)
    } else {
        return Err("Choose an existing projects folder.".into());
    };
    let parent = parent
        .canonicalize()
        .ok()
        .filter(|path| path.is_dir())
        .ok_or("Choose an existing projects folder.")?;

    let stem: String = name
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .to_lowercase()
        .chars()
        .take(48)
        .collect();
    let stem = stem.trim_end_matches('-');
    let stem = if stem.is_empty() { "project" } else { stem };
    let fallback = format!("{stem}-{project_id}");
    // Reserve a fresh directory without adopting existing repositories. Keep the
    // ownership marker in Git metadata so it doesn't appear in the project diff.
    let reserved = matches!(stem, "con" | "prn" | "aux" | "nul")
        || (stem.len() == 4
            && (stem.starts_with("com") || stem.starts_with("lpt"))
            && stem.as_bytes()[3].is_ascii_digit());
    for leaf in [stem, fallback.as_str()]
        .into_iter()
        .skip(usize::from(reserved))
    {
        let workspace = parent.join(leaf);
        let marker = workspace.join(".git/arthur-studio-project");
        match fs::create_dir(&workspace) {
            Ok(()) => {
                let initialized = Command::new("git")
                    .args(["init", "--quiet"])
                    .current_dir(&workspace)
                    .env_remove("GIT_DIR")
                    .env_remove("GIT_WORK_TREE")
                    .env_remove("GIT_COMMON_DIR")
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .is_ok_and(|status| status.success());
                if !initialized {
                    let _ = fs::remove_dir(&workspace);
                    return Err("Arthur couldn't initialize Git. Check that Git is installed and the projects folder is writable.".into());
                }
                atomic_write(&marker, project_id.as_bytes()).map_err(disk_error)?;
                return Ok(workspace);
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                if fs::symlink_metadata(&workspace).is_ok_and(|entry| entry.is_dir())
                    && fs::symlink_metadata(workspace.join(".git"))
                        .is_ok_and(|entry| entry.is_dir())
                    && fs::symlink_metadata(&marker).is_ok_and(|entry| entry.is_file())
                    && fs::read_to_string(&marker).is_ok_and(|id| id == project_id)
                {
                    return Ok(workspace);
                }
            }
            Err(error) => return Err(disk_error(error)),
        }
    }
    Err("Both workspace names are already taken. Choose another projects folder.".into())
}

fn prompt_bytes(path: &Path) -> Result<Vec<u8>> {
    if !path.is_absolute() || !fs::symlink_metadata(path).is_ok_and(|info| info.is_file()) {
        return Err("Choose an absolute path to a regular Markdown file.".into());
    }
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(MAX_PROMPT + 1).read_to_end(&mut bytes))
        .map_err(disk_error)?;
    if bytes.len() as u64 > MAX_PROMPT
        || bytes.contains(&0)
        || !std::str::from_utf8(&bytes).is_ok_and(|text| !text.trim().is_empty())
    {
        return Err("The Markdown must be non-empty UTF-8 text, up to 256 KiB.".into());
    }
    Ok(bytes)
}

fn ensure_host(config: &Config) -> Result<()> {
    let status = call(config, &["host", "status"], &[0]);
    let status = match status {
        Ok(status) => status,
        Err(_) => {
            call(config, &["host", "start", "--mode", MODE], &[0])?;
            call(config, &["host", "status"], &[0])?
        }
    };
    if status["ready"] != true
        || status["managedAdmission"] != "active"
        || !status["operations"]
            .as_array()
            .is_some_and(|ops| ops.iter().any(|op| op == "submit"))
    {
        return Err("Nexus host is running but managed submission is unavailable.".into());
    }
    let modes = call(config, &["modes"], &[0])?;
    if !modes["modes"].as_array().is_some_and(|modes| {
        modes
            .iter()
            .any(|mode| mode["id"] == MODE && mode["ready"] == true && mode["submittable"] == true)
    }) {
        return Err(
            "Nexus Engineering v2 is unavailable. Check its configuration in Nexus.".into(),
        );
    }
    let credentials = call(config, &["credentials", "list", "OPENCODE_API_KEY"], &[0])?;
    if !credentials["credentials"].as_array().is_some_and(|items| {
        items
            .iter()
            .any(|item| item["ref"] == "OPENCODE_API_KEY" && item["configured"] == true)
    }) {
        return Err("Configure the Engineering v2 credential in Nexus before submitting.".into());
    }
    Ok(())
}

fn submit(folder: &Path, run: &mut Run) -> Result<()> {
    let prompt = folder.join(format!("{}.md", run.id));
    let prompt = prompt.to_str().ok_or("Studio requires a UTF-8 path.")?;
    let key = format!("arthur-{}", run.id);
    let response = call(
        &run.config,
        &[
            "submit",
            "--workspace",
            &run.config.workspace,
            "--mode",
            &run.mode,
            "--prompt-file",
            prompt,
            "--idempotency-key",
            &key,
        ],
        &[0],
    );
    match response {
        Ok(data) => {
            if let (Some(task), Some(session), Some(_), Some(_)) = (
                data["taskId"].as_str().filter(|id| !id.is_empty()),
                data["sessionId"].as_str().filter(|id| !id.is_empty()),
                data["status"].as_str(),
                data["revision"].as_str(),
            ) {
                run.task_id = Some(task.into());
                run.session_id = Some(session.into());
                run.snapshot = Some(data);
                run.error = None;
            } else {
                run.error = Some("Nexus returned an incomplete submission receipt.".into());
            }
        }
        Err(error) => {
            run.rejected = matches!(
                error.code.as_deref(),
                Some(
                    "USAGE"
                        | "PROMPT_UNREADABLE"
                        | "PROMPT_INVALID_UTF8"
                        | "PROMPT_LIMIT"
                        | "PROMPT_BUDGET_UNVERIFIABLE"
                        | "WORKSPACE_INVALID"
                        | "SUBMISSION_REJECTED"
                )
            );
            if matches!(
                error.code.as_deref(),
                Some("SUBMISSION_UNCERTAIN" | "SUBMISSION_REJECTED")
            ) {
                run.task_id = error.task_id.filter(|id| !id.is_empty());
            }
            run.error = Some(error.message);
        }
    }
    persist(folder, run)
}

fn terminal(status: &Value) -> bool {
    matches!(
        status.as_str(),
        Some("completed" | "failed" | "cancelled" | "interrupted")
    )
}

fn workspace_absent(run: &Run) -> bool {
    Path::new(&run.config.workspace)
        .try_exists()
        .is_ok_and(|exists| !exists)
}

fn refresh(folder: &Path, run: &mut Run) -> Result<()> {
    let id = run
        .task_id
        .as_deref()
        .ok_or("Retry the submission to recover its task ID.")?;
    let mut view = match call(&run.config, &["status", id], &[0]) {
        Ok(view) => view,
        Err(error) if error.code.as_deref() == Some("NOT_FOUND") && workspace_absent(run) => {
            run.workspace_missing = true;
            run.error = Some("The saved workspace folder is missing. Restore it and refresh, or submit a new task to create a workspace.".into());
            return persist(folder, run);
        }
        Err(error) => return Err(error.into()),
    };
    if view["taskId"] != id || !view["status"].is_string() || !view["revision"].is_string() {
        return Err("Nexus returned an invalid task status.".into());
    }
    // Status already includes the latest reply for a blocked or active task.
    // Read the separate result before recording a terminal snapshot so polling
    // retries a temporarily unavailable result instead of stopping early.
    if terminal(&view["status"]) {
        let result = call(&run.config, &["result", id], &[0, 5, 6, 7])?;
        if result["taskId"] != id || result["revision"] != view["revision"] {
            return Err("Nexus updated the result. Refresh to read the latest version.".into());
        }
        for field in [
            "reply",
            "summary",
            "turn",
            "sentryQa",
            "review",
            "verification",
        ] {
            if !result[field].is_null() {
                view[field] = result[field].clone();
            }
        }
    }
    let was_missing = std::mem::take(&mut run.workspace_missing);
    let changed = run.error.take().is_some() || was_missing || run.snapshot.as_ref() != Some(&view);
    run.session_id = view["sessionId"]
        .as_str()
        .map(str::to_owned)
        .or(run.session_id.take());
    if changed {
        run.snapshot = Some(view);
        persist(folder, run)?;
    }
    Ok(())
}

fn studio(
    folder: &Path,
    home: &Path,
    project_id: &str,
    project_name: &str,
    request: Request,
) -> Result<Studio> {
    let _guard = STUDIO.lock().map_err(disk_error)?;
    let install = home.join("Nexus-Demo-Worktree/root");
    let latest_export = read_optional(&folder.join("latest-export"))?;
    let mut run: Option<Run> = match read_optional(&folder.join("latest-run"))? {
        Some(id) => {
            let id = Uuid::parse_str(&id).map_err(disk_error)?;
            let text = fs::read_to_string(folder.join(format!("{id}.json"))).map_err(disk_error)?;
            Some(serde_json::from_str(&text).map_err(disk_error)?)
        }
        None => None,
    };
    match request {
        Request::Load => {}
        Request::Submit { mut config } => {
            if run.as_ref().is_some_and(|run| {
                !run.rejected
                    && !(run.workspace_missing && workspace_absent(run))
                    && !run
                        .snapshot
                        .as_ref()
                        .is_some_and(|view| terminal(&view["status"]))
            }) {
                return Err("This project already has an unfinished submission.".into());
            }
            validate_config(&config)?;
            let bytes = prompt_bytes(Path::new(&config.prompt_path))?;
            ensure_host(&config)?;
            let workspace_path =
                prepare_workspace(home, &config.projects_root, project_id, project_name)?;
            config.projects_root = workspace_path
                .parent()
                .and_then(Path::to_str)
                .ok_or("Studio requires a UTF-8 projects folder path.")?
                .into();
            config.workspace = workspace_path
                .to_str()
                .ok_or("Studio requires a UTF-8 workspace path.")?
                .into();
            let workspace = call(
                &config,
                &["workspace", "add", "--path", &config.workspace],
                &[0],
            )?;
            let workspace_id = workspace["workspaceId"]
                .as_str()
                .ok_or("Nexus didn't register the workspace.")?;
            config.workspace = workspace["path"]
                .as_str()
                .ok_or("Nexus didn't return the workspace path.")?
                .into();
            let id = Uuid::new_v4();
            let mut next = Run {
                id,
                mode: MODE.into(),
                config,
                submitted_at: OffsetDateTime::now_utc()
                    .format(&Rfc3339)
                    .map_err(disk_error)?,
                workspace_id: workspace_id.into(),
                task_id: None,
                session_id: None,
                snapshot: None,
                error: None,
                rejected: false,
                workspace_missing: false,
            };
            fs::create_dir_all(folder).map_err(disk_error)?;
            atomic_write(&folder.join(format!("{id}.md")), &bytes).map_err(disk_error)?;
            persist(folder, &next)?;
            atomic_write(&folder.join("latest-run"), id.to_string().as_bytes())
                .map_err(disk_error)?;
            submit(folder, &mut next)?;
            run = Some(next);
        }
        Request::Retry | Request::Refresh | Request::Cancel | Request::Respond { .. } => {
            let current = run
                .as_mut()
                .ok_or("There is no Nexus run for this project.")?;
            match request {
                Request::Retry if current.task_id.is_none() && !current.rejected => {
                    ensure_host(&current.config)?;
                    submit(folder, current)?;
                }
                Request::Retry => {
                    ensure_host(&current.config)?;
                    refresh(folder, current)?;
                }
                Request::Refresh => refresh(folder, current)?,
                Request::Cancel => {
                    let id = current
                        .task_id
                        .as_deref()
                        .ok_or("Recover the Nexus task ID first.")?;
                    call(&current.config, &["cancel", id], &[0])?;
                    refresh(folder, current)?;
                }
                Request::Respond {
                    action_id,
                    revision,
                    choice_id,
                } => {
                    refresh(folder, current)?;
                    if current.workspace_missing {
                        return Err("Restore the workspace before responding to this task.".into());
                    }
                    let view = current.snapshot.as_ref().expect("refreshed task");
                    let offered = view["operatorActions"].as_array().is_some_and(|actions| {
                        actions.iter().any(|action| {
                            action["id"] == action_id
                                && action["revision"] == revision
                                && action["choices"].as_array().is_some_and(|choices| {
                                    choices.iter().any(|choice| choice["id"] == choice_id)
                                })
                        })
                    });
                    if !offered {
                        return Err(
                            "Nexus updated this action. Refresh to see the current choices.".into(),
                        );
                    }
                    let id = current.task_id.as_deref().expect("refreshed task ID");
                    call(
                        &current.config,
                        &[
                            "respond",
                            id,
                            "--request",
                            &action_id,
                            "--choice",
                            &choice_id,
                            "--revision",
                            &revision,
                        ],
                        &[0],
                    )?;
                    refresh(folder, current)?;
                }
                _ => unreachable!(),
            }
        }
    }
    let mut defaults = run
        .as_ref()
        .map(|run| run.config.clone())
        .unwrap_or_else(|| Config {
            node_path: install
                .join(if cfg!(windows) {
                    "runtime/node/node.exe"
                } else {
                    "runtime/node/bin/node"
                })
                .to_string_lossy()
                .into_owned(),
            cli_path: install
                .join("scripts/nexus-cli.cjs")
                .to_string_lossy()
                .into_owned(),
            projects_root: String::new(),
            workspace: String::new(),
            prompt_path: String::new(),
        });
    if defaults.projects_root.is_empty() {
        defaults.projects_root = Path::new(&defaults.workspace)
            .parent()
            .filter(|parent| parent.is_absolute())
            .map(Path::to_path_buf)
            .unwrap_or_else(|| home.join("Projects"))
            .to_string_lossy()
            .into_owned();
    }
    defaults.workspace.clear();
    Ok(Studio {
        defaults,
        latest_export,
        run,
    })
}

#[tauri::command]
pub async fn nexus_studio(
    app: AppHandle,
    store: State<'_, RuntimeHandle>,
    project_id: String,
    request: Request,
) -> Result<Studio> {
    if cfg!(mobile) {
        return Err("Arthur Studio requires Arthur desktop.".into());
    }
    let project = store
        .get_project(&project_id)
        .map_err(|error| error.message())?;
    let folder = project_folder(store.data_root(), &project_id)?;
    let home = app.path().home_dir().map_err(disk_error)?;
    tauri::async_runtime::spawn_blocking(move || {
        studio(&folder, &home, &project.id, &project.name, request)
    })
    .await
    .map_err(|_| "Arthur couldn't run the Nexus operation.".to_string())?
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn workspace_creation_reuses_its_own_folder_and_leaves_name_collisions_alone() {
        let root = tempfile::tempdir().unwrap();
        let parent = root.path().join("Projects");
        fs::create_dir(&parent).unwrap();
        let existing = parent.join("bean-shop");
        fs::create_dir(&existing).unwrap();
        fs::write(existing.join("keep.txt"), "existing project").unwrap();

        let workspace = prepare_workspace(root.path(), "Projects", "id", "Bean Shop").unwrap();
        assert_eq!(
            workspace,
            parent.canonicalize().unwrap().join("bean-shop-id")
        );
        assert!(workspace.join(".git/HEAD").is_file());
        assert_eq!(
            prepare_workspace(root.path(), "~/Projects", "id", "Bean Shop").unwrap(),
            workspace
        );
        assert_eq!(
            fs::read_to_string(existing.join("keep.txt")).unwrap(),
            "existing project"
        );
        assert!(!existing.join(".git").exists());
    }

    #[test]
    fn lost_receipt_replays_the_same_prompt_and_key_after_reload() {
        let root = tempfile::tempdir().unwrap();
        let base = root.path();
        let node = base.join("node");
        let cli = base.join("nexus-cli.cjs");
        let prompt = base.join("master.md");
        let jobs = base.join("jobs");
        fs::write(&cli, "").unwrap();
        fs::write(&prompt, "# Original brief").unwrap();
        fs::write(
            &node,
            r##"#!/bin/sh
shift
marker="$1.marker"
shift
case "$1" in
  host) data='{"ready":true,"managedAdmission":"active","operations":["submit"]}' ;;
  modes) data='{"modes":[{"id":"engineering-v2","ready":true,"submittable":true}]}' ;;
  credentials) data='{"credentials":[{"ref":"OPENCODE_API_KEY","configured":true}]}' ;;
  workspace) data=$(printf '{"workspaceId":"workspace-id","path":"%s"}' "$4") ;;
  submit)
    if [ ! -f "$marker" ]; then
      printf '%s\n' "$9" > "$marker"
      exit 8
    fi
    [ "$9" = "$(cat "$marker")" ] || exit 9
    [ "$(cat "$7")" = "# Original brief" ] || exit 9
    data='{"taskId":"task-id","sessionId":"session-id","status":"accepted","revision":"1"}'
    ;;
  status)
    if [ ! -d "$(dirname "$marker")/bean-shop" ]; then
      printf '%s\n' '{"schemaVersion":1,"ok":false,"error":{"code":"NOT_FOUND"}}'
      exit 4
    fi
    data='{"taskId":"task-id","sessionId":"session-id","status":"completed","revision":"2","sentryQa":{"status":"completed","findings":0}}' ;;
  result) data='{"taskId":"task-id","status":"completed","revision":"2","reply":{"text":"Built the project"}}' ;;
  *) exit 9 ;;
esac
printf '{"schemaVersion":1,"ok":true,"data":%s}\n' "$data"
"##,
        )
        .unwrap();
        fs::set_permissions(&node, fs::Permissions::from_mode(0o700)).unwrap();
        let config = Config {
            node_path: node.to_str().unwrap().into(),
            cli_path: cli.to_str().unwrap().into(),
            projects_root: base.to_str().unwrap().into(),
            workspace: String::new(),
            prompt_path: prompt.to_str().unwrap().into(),
        };

        let first = studio(
            &jobs,
            base,
            "project-id",
            "Bean Shop",
            Request::Submit { config },
        )
        .unwrap()
        .run
        .unwrap();
        assert_eq!(
            Path::new(&first.config.workspace),
            base.canonicalize().unwrap().join("bean-shop")
        );
        assert!(Path::new(&first.config.workspace)
            .join(".git/HEAD")
            .is_file());
        assert!(first.task_id.is_none());
        assert!(first.error.is_some());
        fs::write(&prompt, "# Edited after submission").unwrap();

        let retry = studio(&jobs, base, "project-id", "Bean Shop", Request::Retry)
            .unwrap()
            .run
            .unwrap();
        assert_eq!(retry.id, first.id);
        assert_eq!(retry.task_id.as_deref(), Some("task-id"));
        let workspace = Path::new(&retry.config.workspace);
        let moved = base.join("moved");
        fs::rename(workspace, &moved).unwrap();
        let missing = studio(&jobs, base, "project-id", "Bean Shop", Request::Refresh)
            .unwrap()
            .run
            .unwrap();
        assert!(missing.workspace_missing);
        assert_eq!(missing.snapshot.unwrap()["status"], "accepted");
        fs::rename(&moved, workspace).unwrap();

        let final_run = studio(&jobs, base, "project-id", "Bean Shop", Request::Refresh)
            .unwrap()
            .run
            .unwrap();
        assert!(!final_run.workspace_missing);
        let view = final_run.snapshot.unwrap();
        assert_eq!(view["status"], "completed");
        assert_eq!(view["sentryQa"]["findings"], 0);
        assert_eq!(view["reply"]["text"], "Built the project");
    }
}
