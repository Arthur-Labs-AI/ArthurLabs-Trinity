use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Manager, State};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};
use uuid::Uuid;

use crate::runtime::RuntimeHandle;

const MODE: &str = "nova";
const CONTRACT: &str = "nexus.nova-cli/1";
const BRIEF_FILE: &str = "ARTHUR_BRIEF.md";
const MAX_PROMPT: u64 = 256 * 1024;
/// Nova takes at most 4000 characters of task text; the brief itself travels as a file.
const MAX_TASK: usize = 3900;
const MAX_RESPONSE: u64 = 8 * 1024 * 1024;
const MAX_ACTIVITY: usize = 200;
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
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Request {
    Load,
    Submit {
        config: Config,
    },
    Retry,
    Refresh,
    Cancel,
    Resume,
    Finalize,
    /// A new Nova feature, in the same workspace, for the findings the last one left open.
    Repair,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Run {
    id: Uuid,
    mode: String,
    config: Config,
    submitted_at: String,
    #[serde(default)]
    feature_id: Option<String>,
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
    exit: Option<i32>,
}

impl From<&str> for CliError {
    fn from(message: &str) -> Self {
        Self {
            message: message.into(),
            code: None,
            exit: None,
        }
    }
}

impl From<CliError> for String {
    fn from(error: CliError) -> Self {
        error.message
    }
}

fn clip(text: &str, limit: usize) -> String {
    text.chars().take(limit).collect()
}

/// Runs the Nexus CLI once. `nova` commands answer in the `nexus.nova-cli/1` contract, the others in
/// schema version 1. `any_exit` is for `nova result`, whose exit code reports the phase.
fn call(config: &Config, args: &[&str], any_exit: bool) -> std::result::Result<Value, CliError> {
    let mut command = Command::new(&config.node_path);
    command
        .arg("--")
        .arg(&config.cli_path)
        .args(args)
        .arg("--json")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if let Some(root) = Path::new(&config.cli_path).parent().and_then(Path::parent) {
        command.current_dir(root);
    }
    let mut child = command
        .spawn()
        .map_err(|_| CliError::from("Couldn't launch Nexus. Check the Node and CLI paths."))?;
    let stdout = child.stdout.take().expect("stdout is piped");
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout.take(MAX_RESPONSE + 1).read_to_end(&mut bytes)?;
        Ok::<_, io::Error>(bytes)
    });
    let slow = matches!(args, ["host", "start", ..] | ["nova", "submit", ..]);
    let deadline = Instant::now() + Duration::from_secs(if slow { 120 } else { 40 });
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
    let bytes = reader
        .join()
        .ok()
        .and_then(std::result::Result::ok)
        .ok_or_else(|| CliError::from("Nexus returned an unreadable CLI response."))?;
    if bytes.len() as u64 > MAX_RESPONSE {
        return Err("Nexus returned a response larger than Arthur can display.".into());
    }
    let envelope: Value = std::str::from_utf8(&bytes)
        .ok()
        .and_then(|text| text.lines().rev().find(|line| line.starts_with('{')))
        .and_then(|line| serde_json::from_str(line).ok())
        .ok_or_else(|| CliError::from("Nexus returned an unreadable CLI response."))?;
    let supported = if args.first() == Some(&"nova") {
        envelope["contract"] == CONTRACT
    } else {
        envelope["schemaVersion"] == 1
    };
    if !supported {
        return Err("This Nexus CLI uses an unsupported response contract.".into());
    }
    if envelope["ok"] != true {
        let code = envelope["error"]["code"].as_str().filter(|code| {
            !code.is_empty()
                && code.len() <= 64
                && code.bytes().all(|ch| ch.is_ascii_uppercase() || ch == b'_')
        });
        let detail = clip(envelope["error"]["message"].as_str().unwrap_or(""), 400);
        let message = match code {
            Some("HOST_UNAVAILABLE" | "HOST_NOT_READY" | "HOST_DRAINING") => {
                "The Nexus host is unavailable. Open Nexus and try again.".into()
            }
            Some("WORKSPACE_NOT_REGISTERED") => {
                "Nexus doesn't know this project folder yet. Add it as a workspace in Nexus, then submit again.".into()
            }
            Some(code) => format!("Nexus returned {code}. {detail}").trim().to_string(),
            None => "Nexus couldn't complete the request.".into(),
        };
        return Err(CliError {
            message,
            code: code.map(str::to_owned),
            exit: exit.code(),
        });
    }
    if !any_exit && exit.code() != Some(0) {
        return Err("Nexus CLI exited unexpectedly.".into());
    }
    if !envelope["data"].is_object() {
        return Err("Nexus returned no data.".into());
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
    let status = match call(config, &["host", "status"], false) {
        Ok(status) => status,
        Err(_) => {
            call(config, &["host", "start"], false)?;
            call(config, &["host", "status"], false)?
        }
    };
    if status["nova"]["enabled"] != true {
        return Err(
            "Nexus Nova isn't enabled. Run `nexus nova enable` in a terminal, then restart Nexus."
                .into(),
        );
    }
    if status["nova"]["ready"] != true {
        return Err("Nexus Nova isn't ready yet. Check Nexus and try again.".into());
    }
    Ok(())
}

/// The task text Nova receives: a pointer to the brief plus its requirements as at most twelve
/// listed items, which Nova turns into the feature's plan. A short brief without requirements is sent whole.
/// Nova requires every listed item, so optional requirements stay only in the brief. Nova accepts a
/// README as proof only for an item that names it, so a requirement about the README says so.
fn task_prompt(brief: &str) -> String {
    let mut headings: Vec<(&str, &str, bool)> = Vec::new();
    for line in brief.lines() {
        if let Some(heading) = line.strip_prefix("### ").filter(|h| h.starts_with("REQ-")) {
            let (id, title) = heading.split_once(' ').unwrap_or((heading, ""));
            headings.push((id, title.trim(), false));
        } else if line.starts_with("- Statement: README ") {
            if let Some(last) = headings.last_mut() {
                last.2 = true;
            }
        }
    }
    let requirements: Vec<(&str, String)> = headings
        .iter()
        .filter(|(_, title, _)| !title.starts_with("[optional]"))
        .map(|&(id, title, readme)| {
            let title = title.strip_prefix("[required]").unwrap_or(title).trim();
            if readme && !title.to_lowercase().contains("readme") {
                (id, format!("{title} (README)"))
            } else {
                (id, title.to_string())
            }
        })
        .collect();
    if headings.is_empty() && brief.encode_utf16().count() <= MAX_TASK {
        return brief.to_string();
    }
    let mut task = format!("Build the project specified in {BRIEF_FILE} at the repository root. Read that whole file before changing anything: its requirements, acceptance criteria, constraints and non-goals are authoritative.\n");
    if requirements.is_empty() {
        task.push_str("- Implement everything the brief requires\n- Verify the result against the brief's acceptance criteria\n");
    }
    for group in requirements.chunks(requirements.len().div_ceil(12).max(1)) {
        let ids: Vec<&str> = group.iter().map(|(id, _)| *id).collect();
        let titles: Vec<&str> = group.iter().map(|(_, title)| title.as_str()).collect();
        let item = format!("{}: {}", ids.join(", "), titles.join("; "));
        task.push_str(&format!("- {}\n", clip(&item, 190)));
    }
    task
}

fn conversation(run: &Run) -> String {
    format!("arthur-{}", run.id)
}

fn path_text(path: &Path) -> Result<&str> {
    path.to_str()
        .ok_or_else(|| "Studio requires a UTF-8 path.".into())
}

fn submit(folder: &Path, run: &mut Run) -> Result<()> {
    let brief = fs::read(folder.join(format!("{}.md", run.id))).map_err(disk_error)?;
    atomic_write(&Path::new(&run.config.workspace).join(BRIEF_FILE), &brief).map_err(disk_error)?;
    let task = folder.join(format!("{}.task.md", run.id));
    let key = format!("arthur-{}", run.id);
    let response = call(
        &run.config,
        &[
            "nova",
            "submit",
            "--workspace",
            &run.config.workspace,
            "--prompt-file",
            path_text(&task)?,
            "--kind",
            "feature",
            "--conversation",
            &conversation(run),
            "--idempotency-key",
            &key,
        ],
        false,
    );
    match response {
        Ok(data) => match data["featureId"].as_str().filter(|id| !id.is_empty()) {
            Some(feature) => {
                run.feature_id = Some(feature.into());
                run.error = None;
                persist(folder, run)?;
                // The submission is recorded; a failed first look is retried by polling.
                if let Err(error) = refresh(folder, run) {
                    run.error = Some(error);
                    persist(folder, run)?;
                }
                return Ok(());
            }
            None => run.error = Some("Nexus returned an incomplete submission receipt.".into()),
        },
        Err(error) => {
            // Exit 2, 4 and 5 are final. Anything else may be retried with the same key.
            run.rejected = matches!(error.exit, Some(2 | 4 | 5)) && error.code.is_some();
            run.error = Some(error.message);
        }
    }
    persist(folder, run)
}

fn terminal(view: &Value) -> bool {
    matches!(
        view["phase"].as_str(),
        Some("accepted" | "finished-open" | "rejected" | "failed" | "integrity-error")
    )
}

/// Nothing is running: finished, or waiting for a person.
fn settled(view: &Value) -> bool {
    terminal(view)
        || (view["driverActive"] != true
            && matches!(
                view["phase"].as_str(),
                Some("waiting-operator" | "held" | "blocked" | "task-accepted")
            ))
}

fn workspace_absent(run: &Run) -> bool {
    Path::new(&run.config.workspace)
        .try_exists()
        .is_ok_and(|exists| !exists)
}

fn items(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn finding(value: &Value) -> Value {
    let mut view = json!({ "title": value["title"], "severity": value["severity"] });
    if value["state"].is_string() {
        view["state"] = value["state"].clone();
    }
    view
}

/// The titles of the findings that nothing has resolved or acknowledged.
fn open_findings(view: &Value) -> Vec<String> {
    items(&view["findings"])
        .iter()
        .filter(|finding| {
            !finding["state"]
                .as_str()
                .is_some_and(|state| state.starts_with("resolved") || state == "acknowledged")
        })
        .filter_map(|finding| finding["title"].as_str().map(str::to_string))
        .collect()
}

fn repair_prompt(findings: &[String]) -> String {
    let mut task = format!("Fix the open Sentry findings listed here in the existing project, with a test for each; {BRIEF_FILE} at the repository root stays authoritative.\n");
    for group in findings.chunks(findings.len().div_ceil(12).max(1)) {
        task.push_str(&format!(
            "- {}\n",
            clip(&format!("Fix: {}", group.join("; ")), 190)
        ));
    }
    task
}

/// Every shell command a worker runs is on the timeline; they would push the run's story out.
fn is_command(event: &Value) -> bool {
    let title = event["title"].as_str().unwrap_or("");
    title.starts_with("shell-command") || title.starts_with("Command run by")
}

/// Arthur's view of a feature, merged from Nova's status and the newest page of its timeline.
fn snapshot(
    previous: Option<&Value>,
    status: &Value,
    timeline: &Value,
    findings: Option<&Value>,
    gate: Option<&Value>,
) -> Value {
    let empty = Value::Null;
    let previous = previous.unwrap_or(&empty);
    let mut activity = items(&previous["activity"]).to_vec();
    let mut agents: Vec<String> = items(&previous["qa"]["agents"])
        .iter()
        .filter_map(|agent| agent.as_str().map(str::to_string))
        .collect();
    let mut skipped = previous["qa"]["skipped"] == true;
    for event in items(&timeline["events"]) {
        if event["kind"] == "qa-planned" {
            skipped = event["detail"]["profile"] == "deterministic-only";
        }
        let named = items(&event["detail"]["agents"])
            .iter()
            .chain(std::iter::once(&event["agent"]));
        for agent in named.filter_map(Value::as_str) {
            let agent = agent.trim_start_matches("stack_").trim_end_matches("_main");
            if !agents.iter().any(|known| known == agent) {
                agents.push(agent.into());
            }
        }
        if event["technical"] != true
            && !is_command(event)
            && !activity.iter().any(|known| known["id"] == event["id"])
        {
            activity.push(json!({
                "id": event["id"], "at": event["at"], "lane": event["lane"],
                "title": event["title"], "severity": event["severity"],
            }));
        }
    }
    let excess = activity.len().saturating_sub(MAX_ACTIVITY);
    activity.drain(..excess);
    let stages = items(&timeline["stages"]);
    let sentry = stages
        .iter()
        .rev()
        .find(|stage| stage["kind"] == "sentry" && stage["status"] != "superseded");
    let repairing = stages
        .iter()
        .any(|stage| stage["kind"] == "repair" && stage["status"] == "running");
    let qa_state = if repairing {
        "repairing"
    } else {
        match sentry.and_then(|stage| stage["status"].as_str()) {
            Some("completed") if skipped => "not-required",
            Some("completed") => "passed",
            Some("running" | "pending") => "running",
            Some(_) => "unavailable",
            None => "none",
        }
    };
    let findings: Vec<Value> = match findings {
        Some(result) => items(&result["findings"]).iter().map(finding).collect(),
        None => items(&previous["findings"]).to_vec(),
    };
    let gate = gate.filter(|gate| gate["pending"] == true).map(|gate| {
        json!({
            "gateId": gate["gateId"], "expiresAt": gate["expiresAt"], "expired": gate["expired"],
            "findings": items(&gate["findings"]).iter().map(finding).collect::<Vec<_>>(),
            "escalations": items(&gate["escalations"]).len(),
            "codes": items(&gate["escalations"]).iter().map(|escalation| escalation["code"].clone()).collect::<Vec<_>>(),
        })
    });
    let decision = &status["decision"];
    let finished = (decision["outcome"] == "finished-open").then(
        || json!({ "planVerified": decision["planVerified"] == true, "cause": decision["cause"] }),
    );
    json!({
        "phase": status["phase"],
        "featurePhase": status["featurePhase"],
        "kind": status["kind"],
        "driverActive": status["driverActive"] == true,
        "reason": status["reason"],
        "completion": status["completion"],
        "qa": { "state": qa_state, "agents": agents, "skipped": skipped,
                "repairs": status["feature"]["repair"]["cycles"].as_u64().unwrap_or(0) },
        "findings": findings,
        "acceptance": status["acceptance"],
        "finished": finished,
        "finalizations": items(&status["submissions"]).iter().filter(|sent| sent["finalize"] == true).count(),
        "residualFindings": items(&status["residualFindings"]).iter().map(finding).collect::<Vec<_>>(),
        "gate": gate,
        "activity": activity,
        "cursor": timeline["cursor"],
    })
}

fn refresh(folder: &Path, run: &mut Run) -> Result<()> {
    let id = run
        .feature_id
        .clone()
        .ok_or("Retry the submission to recover its feature ID.")?;
    let status = match call(&run.config, &["nova", "status", &id], false) {
        Ok(status) => status,
        Err(error) if error.code.as_deref() == Some("NOT_FOUND") && workspace_absent(run) => {
            run.workspace_missing = true;
            run.error = Some("The saved workspace folder is missing. Restore it and refresh, or submit a new task to create a workspace.".into());
            return persist(folder, run);
        }
        Err(error) => return Err(error.into()),
    };
    if status["featureId"] != id.as_str() || !status["phase"].is_string() {
        return Err("Nexus returned an invalid feature status.".into());
    }
    let cursor = run
        .snapshot
        .as_ref()
        .and_then(|view| view["cursor"].as_str())
        .map(str::to_owned);
    let mut args = vec!["nova", "events", id.as_str()];
    if let Some(cursor) = cursor.as_deref() {
        args.extend(["--since", cursor]);
    }
    let timeline = call(&run.config, &args, false)?;
    let moving = matches!(status["phase"].as_str(), Some("running" | "idle"));
    let found = status["feature"]["findings"]["total"].as_u64().unwrap_or(0) > 0;
    let result = if found || !moving {
        Some(call(&run.config, &["nova", "result", &id], true)?)
    } else {
        None
    };
    let gate = if status["phase"] == "waiting-operator" {
        Some(call(&run.config, &["nova", "gate", &id], false)?)
    } else {
        None
    };
    let view = snapshot(
        run.snapshot.as_ref(),
        &status,
        &timeline,
        result.as_ref(),
        gate.as_ref(),
    );
    let was_missing = std::mem::take(&mut run.workspace_missing);
    let changed = run.error.take().is_some() || was_missing || run.snapshot.as_ref() != Some(&view);
    if changed {
        run.snapshot = Some(view);
        persist(folder, run)?;
    }
    Ok(())
}

fn finalize(folder: &Path, run: &mut Run) -> Result<()> {
    refresh(folder, run)?;
    if !run
        .snapshot
        .as_ref()
        .is_some_and(|view| view["phase"] == "task-accepted")
    {
        return Err("This feature isn't ready to be finalized.".into());
    }
    // Nova replays the receipt of a used key, so a finalization that left the feature open needs a new one.
    let key = match run
        .snapshot
        .as_ref()
        .and_then(|view| view["finalizations"].as_u64())
    {
        None | Some(0) => format!("arthur-{}-final", run.id),
        Some(done) => format!("arthur-{}-final-{}", run.id, done + 1),
    };
    call(
        &run.config,
        &[
            "nova",
            "submit",
            "--workspace",
            &run.config.workspace,
            "--prompt",
            "Finalize this feature.",
            "--kind",
            "finalize",
            "--conversation",
            &conversation(run),
            "--idempotency-key",
            &key,
        ],
        false,
    )?;
    refresh(folder, run)
}

/// Where this user's Nexus is installed, if its Node and CLI belong to them and nobody else can
/// change them (`/Users/Shared` is writable by every account).
fn installation(home: &Path) -> PathBuf {
    let shared = home
        .file_name()
        .and_then(|name| name.to_str())
        .map(|user| PathBuf::from(format!("/Users/Shared/Nexus-{user}/root")));
    shared
        .filter(|root| {
            ["", "runtime/node/bin/node", "scripts/nexus-cli.cjs"]
                .iter()
                .all(|part| owned_by_user(home, &root.join(part)))
        })
        .unwrap_or_else(|| home.join("Nexus-Demo-Worktree/root"))
}

#[cfg(unix)]
fn owned_by_user(home: &Path, path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (fs::metadata(home), fs::symlink_metadata(path)) {
        (Ok(home), Ok(item)) => {
            !item.file_type().is_symlink() && item.uid() == home.uid() && item.mode() & 0o022 == 0
        }
        _ => false,
    }
}

#[cfg(not(unix))]
fn owned_by_user(_: &Path, _: &Path) -> bool {
    false
}

fn studio(
    folder: &Path,
    home: &Path,
    project_id: &str,
    project_name: &str,
    request: Request,
) -> Result<Studio> {
    let _guard = STUDIO.lock().map_err(disk_error)?;
    let latest_export = read_optional(&folder.join("latest-export"))?;
    let mut previous = None;
    let mut run: Option<Run> = match read_optional(&folder.join("latest-run"))? {
        Some(id) => {
            let id = Uuid::parse_str(&id).map_err(disk_error)?;
            let text = fs::read_to_string(folder.join(format!("{id}.json"))).map_err(disk_error)?;
            let saved: Value = serde_json::from_str(&text).map_err(disk_error)?;
            // Engineering v2 runs stay on disk; only their folder and brief choices carry over.
            if saved["mode"] == MODE {
                Some(serde_json::from_value(saved).map_err(disk_error)?)
            } else {
                previous = serde_json::from_value::<Config>(saved["config"].clone()).ok();
                None
            }
        }
        None => None,
    };
    match request {
        Request::Load => {}
        Request::Submit { mut config } => {
            if run.as_ref().is_some_and(|run| {
                !run.rejected
                    && !(run.workspace_missing && workspace_absent(run))
                    && !run.snapshot.as_ref().is_some_and(settled)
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
            config.workspace = path_text(&workspace_path)?.into();
            // Registering may be unavailable from the CLI; submitting then says what to do.
            if let Ok(registered) = call(
                &config,
                &["workspace", "add", "--path", &config.workspace],
                false,
            ) {
                if let Some(path) = registered["path"].as_str() {
                    config.workspace = path.into();
                }
            }
            let id = Uuid::new_v4();
            let mut next = Run {
                id,
                mode: MODE.into(),
                config,
                submitted_at: OffsetDateTime::now_utc()
                    .format(&Rfc3339)
                    .map_err(disk_error)?,
                feature_id: None,
                snapshot: None,
                error: None,
                rejected: false,
                workspace_missing: false,
            };
            let brief = std::str::from_utf8(&bytes).map_err(disk_error)?;
            fs::create_dir_all(folder).map_err(disk_error)?;
            atomic_write(&folder.join(format!("{id}.md")), &bytes).map_err(disk_error)?;
            atomic_write(
                &folder.join(format!("{id}.task.md")),
                task_prompt(brief).as_bytes(),
            )
            .map_err(disk_error)?;
            persist(folder, &next)?;
            atomic_write(&folder.join("latest-run"), id.to_string().as_bytes())
                .map_err(disk_error)?;
            submit(folder, &mut next)?;
            run = Some(next);
        }
        Request::Repair => {
            let last = run
                .as_ref()
                .ok_or("There is no Nexus run for this project.")?;
            let view = last
                .snapshot
                .as_ref()
                .filter(|view| settled(view))
                .ok_or("Wait for the current run to stop first.")?;
            let findings = open_findings(view);
            if findings.is_empty() {
                return Err("The last run left no open findings.".into());
            }
            validate_config(&last.config)?;
            if workspace_absent(last) {
                return Err("The saved workspace folder is missing.".into());
            }
            ensure_host(&last.config)?;
            let brief = fs::read(folder.join(format!("{}.md", last.id))).map_err(disk_error)?;
            let id = Uuid::new_v4();
            let mut next = Run {
                id,
                mode: MODE.into(),
                config: last.config.clone(),
                submitted_at: OffsetDateTime::now_utc()
                    .format(&Rfc3339)
                    .map_err(disk_error)?,
                feature_id: None,
                snapshot: None,
                error: None,
                rejected: false,
                workspace_missing: false,
            };
            atomic_write(&folder.join(format!("{id}.md")), &brief).map_err(disk_error)?;
            atomic_write(
                &folder.join(format!("{id}.task.md")),
                repair_prompt(&findings).as_bytes(),
            )
            .map_err(disk_error)?;
            persist(folder, &next)?;
            atomic_write(&folder.join("latest-run"), id.to_string().as_bytes())
                .map_err(disk_error)?;
            submit(folder, &mut next)?;
            run = Some(next);
        }
        other => {
            let current = run
                .as_mut()
                .ok_or("There is no Nexus run for this project.")?;
            match other {
                Request::Retry if current.feature_id.is_none() && !current.rejected => {
                    ensure_host(&current.config)?;
                    submit(folder, current)?;
                }
                Request::Retry => {
                    ensure_host(&current.config)?;
                    refresh(folder, current)?;
                }
                Request::Refresh => refresh(folder, current)?,
                Request::Cancel | Request::Resume => {
                    let verb = if matches!(other, Request::Cancel) {
                        "cancel"
                    } else {
                        "resume"
                    };
                    let id = current
                        .feature_id
                        .as_deref()
                        .ok_or("Recover the Nexus feature ID first.")?;
                    call(&current.config, &["nova", verb, id], false)?;
                    refresh(folder, current)?;
                }
                Request::Finalize => finalize(folder, current)?,
                Request::Load | Request::Submit { .. } | Request::Repair => unreachable!(),
            }
        }
    }
    let install = installation(home);
    let mut defaults = run
        .as_ref()
        .map(|run| run.config.clone())
        .unwrap_or_else(|| {
            let saved = previous.as_ref();
            Config {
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
                projects_root: saved.map(|c| c.projects_root.clone()).unwrap_or_default(),
                workspace: String::new(),
                prompt_path: saved.map(|c| c.prompt_path.clone()).unwrap_or_default(),
            }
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
    fn finalizing_again_after_an_incomplete_finalization_sends_a_new_key() {
        let (root, config) = fake();
        let base = root.path();
        fs::write(base.join("scripts/seen"), "").unwrap();
        let run = step(base, Request::Submit { config }).unwrap();
        fs::write(base.join("scripts/finalized"), "").unwrap();
        step(base, Request::Finalize).unwrap();
        let calls = fs::read_to_string(base.join("scripts/calls")).unwrap();
        let finalize = calls
            .lines()
            .find(|line| line.contains("--kind finalize"))
            .unwrap();
        assert!(finalize.contains(&format!("--idempotency-key arthur-{}-final-2", run.id)));
    }

    #[test]
    fn open_findings_start_a_new_run_in_the_same_workspace() {
        let (root, config) = fake();
        let base = root.path();
        fs::write(base.join("scripts/seen"), "").unwrap();
        fs::write(base.join("scripts/phase"), "waiting-operator").unwrap();
        let first = step(base, Request::Submit { config }).unwrap();
        let next = step(base, Request::Repair).unwrap();
        assert_ne!(next.id, first.id);
        assert_eq!(next.config.workspace, first.config.workspace);
        let brief = Path::new(&next.config.workspace).join(BRIEF_FILE);
        assert!(fs::read_to_string(brief)
            .unwrap()
            .starts_with("# Original brief"));
        let calls = fs::read_to_string(base.join("scripts/calls")).unwrap();
        assert!(calls.contains(&format!("--idempotency-key arthur-{}", next.id)));

        let task = repair_prompt(&["A leak".into()]);
        assert!(task.contains("- Fix: A leak\n"));
        let view = json!({"findings": [
            {"title": "fixed", "state": "resolved-by-retest"},
            {"title": "left", "state": "outstanding"},
        ]});
        assert_eq!(open_findings(&view), ["left"]);
    }

    #[test]
    fn findings_nexus_accepted_without_fixing_reach_the_view() {
        let status = json!({
            "phase": "accepted",
            "acceptance": "accepted-with-residual-findings",
            "residualFindings": [{ "title": "Fractional quantity", "severity": "low", "key": "k" }],
        });
        let view = snapshot(None, &status, &json!({}), None, None);
        assert_eq!(view["acceptance"], "accepted-with-residual-findings");
        assert_eq!(
            view["residualFindings"],
            json!([{ "title": "Fractional quantity", "severity": "low" }])
        );
    }

    #[test]
    fn a_feature_nexus_finished_with_open_findings_is_settled() {
        let status = json!({
            "phase": "finished-open",
            "decision": { "outcome": "finished-open", "cause": "SENTRY_REPAIR_LIMITS", "planVerified": true },
        });
        let view = snapshot(None, &status, &json!({}), None, None);
        assert_eq!(
            view["finished"],
            json!({ "planVerified": true, "cause": "SENTRY_REPAIR_LIMITS" })
        );
        assert!(settled(&view));
    }

    #[test]
    fn a_requirement_about_the_readme_names_it_in_its_task_item() {
        let task = task_prompt(
            "### REQ-001 [required] Local run and project instructions\n- Statement: README MUST document one command.\n### REQ-002 [required] Layout\n- Statement: The site MUST fit and the README MUST list sizes.\n",
        );
        assert!(task.contains("REQ-001: Local run and project instructions (README)\n"));
        assert!(task.contains("REQ-002: Layout\n"));
    }

    #[test]
    fn a_long_brief_becomes_a_short_task_listing_its_requirements() {
        let brief: String = (1..=30)
            .map(|n| {
                let kind = if n == 30 { "optional" } else { "required" };
                format!(
                    "### REQ-{n:03} [{kind}] Requirement title number {n}\n- Statement: {}\n",
                    "x".repeat(900)
                )
            })
            .collect();
        let task = task_prompt(&brief);
        assert!(task.encode_utf16().count() <= MAX_TASK);
        assert!(task.contains("ARTHUR_BRIEF.md"));
        let listed = task.lines().filter(|line| line.starts_with("- ")).count();
        assert!((2..=12).contains(&listed), "{listed}");
        assert!(task.contains("REQ-001") && task.contains("REQ-029"));
        assert!(!task.contains("REQ-030") && !task.contains("[required]"));
        let optional_only = task_prompt("### REQ-001 [optional] Human beta");
        assert!(optional_only.contains("Implement everything the brief requires"));
        assert!(!optional_only.contains("Human beta"));
        assert_eq!(task_prompt("Add a health check."), "Add a health check.");
        assert!(task_prompt(&"word ".repeat(2000)).len() < 600);
    }

    /// A stand-in for `node nexus-cli.cjs`. `phase` holds the phase Nova reports.
    const FAKE: &str = r##"#!/bin/sh
shift
state="$(dirname "$1")"
shift
echo "$*" >> "$state/calls"
ok() { printf '{"contract":"nexus.nova-cli/1","ok":true,"data":%s}\n' "$1"; }
phase="$(cat "$state/phase" 2>/dev/null)"
case "$1 $2" in
  "host status") printf '{"schemaVersion":1,"ok":true,"data":{"nova":{"enabled":true,"ready":true}}}\n' ;;
  "workspace add") printf '{"schemaVersion":1,"ok":false,"error":{"code":"REQUIRED_CAPABILITY_UNAVAILABLE"}}\n'; exit 4 ;;
  "nova submit")
    if [ -f "$state/refuse" ]; then printf '{"contract":"nexus.nova-cli/1","ok":false,"error":{"code":"WORKSPACE_NOT_REGISTERED","message":"no"}}\n'; exit 4; fi
    if [ ! -f "$state/seen" ]; then echo "$*" > "$state/seen"; exit 8; fi
    case "$*" in *"--kind finalize"*) echo accepted > "$state/phase" ;; esac
    ok '{"featureId":"ft_aaaaaaaaaaaa"}' ;;
  "nova status")
    if [ -f "$state/gone" ]; then printf '{"contract":"nexus.nova-cli/1","ok":false,"error":{"code":"NOT_FOUND"}}\n'; exit 4; fi
    sent='[]'; [ -f "$state/finalized" ] && sent='[{"finalize":false},{"finalize":true}]'
    ok "{\"featureId\":\"ft_aaaaaaaaaaaa\",\"submissions\":$sent,\"phase\":\"$phase\",\"kind\":\"feature\",\"driverActive\":false,\"feature\":{\"findings\":{\"total\":0}}}" ;;
  "nova events") ok '{"events":[{"id":"e1","lane":"sentry","kind":"qa-planned","title":"Sentry QA planned","detail":{"profile":"full-fast","agents":["opencode"]}},{"id":"e2","technical":true,"title":"hidden"},{"id":"e3","title":"shell-command succeeded"}],"stages":[{"kind":"sentry","status":"completed"}],"cursor":"next"}' ;;
  "nova result") ok '{"findings":[{"title":"A leak","severity":"high","secret":"x"}]}'; [ "$phase" = accepted ] || exit 6 ;;
  "nova gate") ok '{"pending":true,"gateId":"gate_1","findings":[{"title":"A leak","severity":"high"}],"escalations":[]}' ;;
  "nova cancel"|"nova resume") ok '{}' ;;
  *) exit 9 ;;
esac
"##;

    fn fake() -> (tempfile::TempDir, Config) {
        let root = tempfile::tempdir().unwrap();
        let base = root.path();
        let scripts = base.join("scripts");
        fs::create_dir(&scripts).unwrap();
        let node = base.join("node");
        let cli = scripts.join("nexus-cli.cjs");
        let prompt = base.join("master.md");
        fs::write(&cli, "").unwrap();
        fs::write(&prompt, "# Original brief\n### REQ-001 [required] Greet\n").unwrap();
        fs::write(&node, FAKE).unwrap();
        fs::set_permissions(&node, fs::Permissions::from_mode(0o700)).unwrap();
        fs::write(scripts.join("phase"), "task-accepted").unwrap();
        let config = Config {
            node_path: node.to_str().unwrap().into(),
            cli_path: cli.to_str().unwrap().into(),
            projects_root: base.to_str().unwrap().into(),
            workspace: String::new(),
            prompt_path: prompt.to_str().unwrap().into(),
        };
        (root, config)
    }

    fn step(base: &Path, request: Request) -> Result<Run> {
        studio(&base.join("jobs"), base, "project-id", "Bean Shop", request)
            .map(|view| view.run.unwrap())
    }

    #[test]
    fn a_nova_feature_survives_a_lost_receipt_and_is_followed_to_acceptance() {
        let (root, config) = fake();
        let base = root.path();
        let prompt = PathBuf::from(&config.prompt_path);
        let first = step(base, Request::Submit { config }).unwrap();
        assert!(first.feature_id.is_none() && !first.rejected && first.error.is_some());
        let brief = Path::new(&first.config.workspace).join(BRIEF_FILE);
        assert!(fs::read_to_string(&brief)
            .unwrap()
            .starts_with("# Original brief"));
        fs::write(&prompt, "# Edited after submission").unwrap();

        let retry = step(base, Request::Retry).unwrap();
        assert_eq!(retry.id, first.id);
        assert_eq!(retry.feature_id.as_deref(), Some("ft_aaaaaaaaaaaa"));
        assert!(fs::read_to_string(&brief)
            .unwrap()
            .starts_with("# Original brief"));
        let view = retry.snapshot.unwrap();
        assert_eq!(view["phase"], "task-accepted");
        assert_eq!(view["qa"]["state"], "passed");
        assert_eq!(view["qa"]["agents"], json!(["opencode"]));
        assert_eq!(
            view["findings"],
            json!([{"title":"A leak","severity":"high"}])
        );
        assert_eq!(view["activity"].as_array().unwrap().len(), 1);

        let done = step(base, Request::Finalize).unwrap();
        assert_eq!(done.snapshot.unwrap()["phase"], "accepted");
        let calls = fs::read_to_string(base.join("scripts/calls")).unwrap();
        let submits: Vec<&str> = calls
            .lines()
            .filter(|l| l.starts_with("nova submit"))
            .collect();
        let key = format!("--idempotency-key arthur-{}", first.id);
        assert!(submits[0].contains(&key) && submits[1].contains(&key));
        assert!(submits[0].contains("--kind feature") && submits[2].contains("--kind finalize"));
        assert!(submits[2].contains(&format!("--conversation arthur-{}", first.id)));
        assert!(calls.contains("nova events ft_aaaaaaaaaaaa --since next --json"));
    }

    #[test]
    fn a_refusal_is_final_and_a_gate_or_missing_workspace_is_reported() {
        let (root, config) = fake();
        let base = root.path();
        fs::write(base.join("scripts/refuse"), "").unwrap();
        let refused = step(
            base,
            Request::Submit {
                config: config.clone(),
            },
        )
        .unwrap();
        assert!(refused.rejected);
        assert!(refused.error.unwrap().contains("workspace in Nexus"));

        fs::remove_file(base.join("scripts/refuse")).unwrap();
        fs::write(base.join("scripts/seen"), "").unwrap();
        fs::write(base.join("scripts/phase"), "waiting-operator").unwrap();
        let waiting = step(base, Request::Submit { config }).unwrap();
        assert_eq!(waiting.snapshot.unwrap()["gate"]["gateId"], "gate_1");

        fs::remove_dir_all(&waiting.config.workspace).unwrap();
        fs::write(base.join("scripts/gone"), "").unwrap();
        assert!(step(base, Request::Refresh).unwrap().workspace_missing);
    }

    #[test]
    fn engineering_v2_runs_are_left_behind_and_only_their_choices_carry_over() {
        let (root, config) = fake();
        let jobs = root.path().join("jobs");
        fs::create_dir(&jobs).unwrap();
        let id = Uuid::new_v4();
        let old = json!({"id": id, "mode": "engineering-v2", "config": {"nodePath":"/old","cliPath":"/old","projectsRoot":"/Work","promptPath": config.prompt_path}});
        fs::write(jobs.join(format!("{id}.json")), old.to_string()).unwrap();
        fs::write(jobs.join("latest-run"), id.to_string()).unwrap();
        let view = studio(&jobs, root.path(), "project-id", "Bean Shop", Request::Load).unwrap();
        assert!(view.run.is_none());
        assert_eq!(view.defaults.projects_root, "/Work");
        assert_ne!(view.defaults.node_path, "/old");
    }

    #[test]
    fn an_installation_others_can_change_is_not_trusted() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("node");
        fs::write(&file, "").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(owned_by_user(root.path(), &file));
        fs::set_permissions(&file, fs::Permissions::from_mode(0o777)).unwrap();
        assert!(!owned_by_user(root.path(), &file));
    }
}
