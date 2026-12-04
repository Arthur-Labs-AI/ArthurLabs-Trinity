//! Setting up the models of the local Sentry app from Arthur Trinity.
//!
//! Sentry owns its provider keys. Arthur only forwards what a person types to Sentry's own CLI
//! (inside `Sentry.app`), a secret always on standard input, and never stores, logs or reads one back.
//! Before anything is run, `Sentry.app` must carry the expected developer signature.
//!
//! On Windows Sentry installs per user under `%LOCALAPPDATA%\Sentry`, which only this account can
//! change, and its build is not code-signed. Arthur uses the version that Sentry's own
//! `bin\release-command.json` names, only from Sentry's `distributions` folder, and only when no
//! part of it is a link that could lead to a program elsewhere.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;

const APP: &str = "/Applications/Sentry.app";
const BUNDLE_ID: &str = "io.sentry.qa.desktop";
/// The signature `Sentry.app` must satisfy before Arthur runs it or hands it a key.
const REQUIREMENT: &str = "=anchor apple generic and identifier \"io.sentry.qa.desktop\" and certificate leaf[subject.OU] = \"DXGFMC259H\"";
/// Sentry's secret keys, with the name a person reads.
const SECRETS: [(&str, &str); 6] = [
    ("OPENAI_API_KEY", "OpenAI"),
    ("OPENCODE_API_KEY", "OpenCode"),
    ("OPENROUTER_API_KEY", "OpenRouter"),
    ("DEEPSEEK_API_KEY", "DeepSeek"),
    ("ANTHROPIC_API_KEY", "Anthropic"),
    ("ANTHROPIC_AUTH_TOKEN", "Claude sign-in token"),
];
/// Sentry's agents: the setting that names each one's model, and the reasoning levels it accepts.
const AGENTS: [(&str, &str, &str, &[&str]); 5] = [
    (
        "opencode",
        "OpenCode",
        "SENTRY_OPENCODE_MODEL",
        &["low", "medium", "high"],
    ),
    (
        "chatgpt",
        "ChatGPT",
        "SENTRY_CHATGPT_MODEL",
        &["low", "medium", "high"],
    ),
    (
        "deepseek",
        "DeepSeek",
        "SENTRY_DEEPSEEK_MODEL",
        &["off", "low", "high", "max"],
    ),
    (
        "glm",
        "GLM",
        "SENTRY_GLM_MODEL",
        &["low", "medium", "high", "xhigh", "max"],
    ),
    (
        "claude",
        "Claude",
        "SENTRY_ANTHROPIC_MODEL",
        &["low", "medium", "high", "xhigh", "max"],
    ),
];
const NOT_RUNNING: &str = "SENTRY_DESKTOP_NOT_RUNNING";
const TIMEOUT: Duration = Duration::from_secs(40);
const STARTUP: Duration = Duration::from_secs(30);
const MAX_RESPONSE: u64 = 1024 * 1024;

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Request {
    Load,
    SetKey { name: String, value: String },
    ClearKey { name: String },
    SetModel { agent: String, model: String },
    SetEffort { agent: String, level: String },
    Open,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Key {
    name: &'static str,
    label: &'static str,
    configured: bool,
    /// Sentry has an entry it cannot read; entering the key again replaces it.
    unreadable: bool,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Agent {
    id: &'static str,
    label: &'static str,
    model: Option<String>,
    effort: String,
    levels: &'static [&'static str],
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct State {
    installed: bool,
    running: bool,
    keys: Vec<Key>,
    agents: Vec<Agent>,
}

impl State {
    fn empty(installed: bool) -> Self {
        Self {
            installed,
            running: false,
            keys: Vec::new(),
            agents: Vec::new(),
        }
    }
}

/// How Sentry's CLI is launched.
struct Cli {
    program: PathBuf,
    leading: Vec<PathBuf>,
}

#[derive(Debug)]
struct Failure {
    code: String,
}

impl Failure {
    fn new(code: &str) -> Self {
        Self { code: code.into() }
    }
    /// What the person reads. Sentry's own wording is never passed on, so nothing typed can be echoed.
    fn message(&self) -> String {
        match self.code.as_str() {
            NOT_RUNNING => "Sentry isn't open. Open Sentry and try again.",
            "INVALID_ARGUMENT" => "Sentry didn't accept that value.",
            "TIMEOUT" => "Sentry didn't answer in time.",
            _ => "Sentry couldn't complete that.",
        }
        .into()
    }
}

fn run(cli: &Cli, args: &[&str], stdin: Option<&str>) -> Result<Value, Failure> {
    let mut child = super::without_console(&mut Command::new(&cli.program))
        .args(&cli.leading)
        .args(args)
        .arg("--json")
        .env("ELECTRON_RUN_AS_NODE", "1")
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| Failure::new("LAUNCH"))?;
    if let (Some(text), Some(mut pipe)) = (stdin, child.stdin.take()) {
        // Dropping the pipe afterwards ends the input.
        if pipe.write_all(text.as_bytes()).is_err() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Failure::new("LAUNCH"));
        }
    }
    let stdout = child.stdout.take().expect("stdout is piped");
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout
            .take(MAX_RESPONSE)
            .read_to_end(&mut bytes)
            .map(|_| bytes)
    });
    let deadline = Instant::now() + TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(_)) if reader.is_finished() => break,
            Ok(_) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(25)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Failure::new("TIMEOUT"));
            }
        }
    }
    let bytes = reader
        .join()
        .ok()
        .and_then(Result::ok)
        .ok_or_else(|| Failure::new("UNREADABLE"))?;
    let envelope: Value = serde_json::from_slice(&bytes).map_err(|_| Failure::new("UNREADABLE"))?;
    if envelope["schemaVersion"] != 1 {
        return Err(Failure::new("UNREADABLE"));
    }
    if envelope["ok"] == true {
        return Ok(envelope["data"].clone());
    }
    Err(Failure::new(
        envelope["error"]["code"].as_str().unwrap_or("UNKNOWN"),
    ))
}

fn load(cli: &Cli) -> Result<State, String> {
    let status = match run(cli, &["provider", "status"], None) {
        Ok(data) => data,
        Err(failure) if failure.code == NOT_RUNNING => return Ok(State::empty(true)),
        Err(failure) => return Err(failure.message()),
    };
    let settings = run(cli, &["settings", "show"], None).map_err(|failure| failure.message())?;
    let providers = status["providers"]
        .as_array()
        .ok_or_else(|| Failure::new("UNREADABLE").message())?;
    let entry = |name: &str| providers.iter().find(|item| item["name"] == name);
    let configured = |name: &str| entry(name).is_some_and(|item| item["configured"] == true);
    let keys = SECRETS
        .iter()
        .map(|(name, label)| Key {
            name,
            label,
            configured: configured(name),
            unreadable: entry(name).is_some_and(|item| item["source"] == "unavailable"),
        })
        .collect();
    let agents = AGENTS
        .iter()
        .map(|(id, label, model_key, levels)| Agent {
            id,
            label,
            // For a setting that is not a secret, Sentry's hint is its current value.
            model: entry(model_key)
                .filter(|_| configured(model_key))
                .and_then(|item| item["hint"].as_str())
                .filter(|value| valid_model(value))
                .map(str::to_string),
            effort: settings["reasoningEffort"][*id]
                .as_str()
                .unwrap_or("default")
                .to_string(),
            levels,
        })
        .collect();
    Ok(State {
        installed: true,
        running: true,
        keys,
        agents,
    })
}

fn secret_name(name: &str) -> Result<&'static str, String> {
    SECRETS
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(known, _)| *known)
        .ok_or_else(|| "That isn't a Sentry key.".into())
}

fn agent(id: &str) -> Result<(&'static str, &'static str, &'static [&'static str]), String> {
    AGENTS
        .iter()
        .find(|(known, ..)| *known == id)
        .map(|(known, _, model_key, levels)| (*known, *model_key, *levels))
        .ok_or_else(|| "That isn't a Sentry agent.".into())
}

fn valid_model(model: &str) -> bool {
    !model.is_empty()
        && model.len() <= 120
        && !model.starts_with('-')
        && model
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || "._:/-".contains(ch))
}

fn apply(cli: &Cli, request: Request) -> Result<State, String> {
    let send = |args: &[&str], stdin: Option<&str>| {
        run(cli, args, stdin)
            .map(|_| ())
            .map_err(|failure| failure.message())
    };
    match request {
        Request::Load | Request::Open => {}
        Request::SetKey { name, value } => {
            let name = secret_name(&name)?;
            let value = value.trim();
            if value.len() < 8
                || value.len() > 512
                || !value.chars().all(|ch| ch.is_ascii_graphic())
            {
                return Err("That doesn't look like an API key.".into());
            }
            send(&["provider", "set", name, "--stdin"], Some(value))?;
        }
        Request::ClearKey { name } => {
            send(&["provider", "clear", secret_name(&name)?], None)?;
        }
        Request::SetModel { agent: id, model } => {
            let (_, model_key, _) = agent(&id)?;
            let model = model.trim();
            if !valid_model(model) {
                return Err("That isn't a valid model name.".into());
            }
            send(&["provider", "set", model_key, "--value", model], None)?;
        }
        Request::SetEffort { agent: id, level } => {
            let (id, _, levels) = agent(&id)?;
            if level != "default" && !levels.contains(&level.as_str()) {
                return Err("That agent doesn't take this reasoning level.".into());
            }
            send(&["settings", "effort", id, &level], None)?;
        }
    }
    load(cli)
}

fn verified(app: &Path) -> bool {
    Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict", "-R", REQUIREMENT])
        .arg(app)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// A Sentry installation Arthur may run: its CLI, and how to open the app.
struct Install {
    cli: Cli,
    open: Opener,
}

enum Opener {
    Mac,
    /// `Sentry.exe`, started in app mode the way Nexus starts it on Windows.
    Windows(PathBuf),
}

impl Opener {
    fn open(&self) -> bool {
        match self {
            Opener::Mac => Command::new("/usr/bin/open")
                .args(["-b", BUNDLE_ID])
                .status()
                .is_ok_and(|status| status.success()),
            Opener::Windows(exe) => {
                let mut command = Command::new(exe);
                command
                    .arg("--sentry-app")
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null());
                if let Some(dir) = exe.parent() {
                    command.current_dir(dir);
                }
                command.spawn().is_ok()
            }
        }
    }
}

fn mac_install() -> Result<Option<Install>, String> {
    let app = Path::new(APP);
    let script = app.join("Contents/Resources/cli/sentry-cli.cjs");
    if !script.is_file() {
        return Ok(None);
    }
    if !verified(app) {
        return Err("Sentry.app's signature couldn't be verified, so Arthur won't use it.".into());
    }
    Ok(Some(Install {
        cli: Cli {
            program: app.join("Contents/MacOS/Sentry"),
            leading: vec![script],
        },
        open: Opener::Mac,
    }))
}

/// A real file or folder, not a link to one somewhere else.
fn plain(path: &Path, dir: bool) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|meta| {
        !meta.file_type().is_symlink() && if dir { meta.is_dir() } else { meta.is_file() }
    })
}

/// The Sentry version that `%LOCALAPPDATA%\Sentry\bin\release-command.json` names. `None` when Sentry
/// isn't installed; an error when the named version lies outside Sentry's own distributions folder.
fn windows_install(local_app_data: &Path) -> Result<Option<Install>, String> {
    const MISPLACED: &str =
        "Sentry's installation isn't where Arthur expects it, so Arthur won't use it.";
    let sentry = local_app_data.join("Sentry");
    let pointer = sentry.join("bin").join("release-command.json");
    let Ok(text) = std::fs::read_to_string(&pointer) else {
        return Ok(None);
    };
    let launcher = serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}'))
        .ok()
        .and_then(|value| value["launcherPath"].as_str().map(PathBuf::from))
        .ok_or_else(|| "Sentry's installation couldn't be read.".to_string())?;
    let release = launcher.parent().ok_or(MISPLACED)?;
    let distributions = sentry.join("distributions");
    // Compared as resolved paths: Windows paths may differ in letter case or spelling.
    let inside = match (release.canonicalize(), distributions.canonicalize()) {
        (Ok(release), Ok(distributions)) => {
            release.strip_prefix(&distributions).is_ok_and(|rest| {
                rest.components().count() == 2
                    && rest
                        .components()
                        .all(|part| matches!(part, std::path::Component::Normal(_)))
            })
        }
        _ => false,
    };
    if !release.is_absolute() || !inside {
        return if release.exists() {
            Err(MISPLACED.into())
        } else {
            Ok(None)
        };
    }
    let exe = release.join("desktop").join("Sentry.exe");
    let script = release.join("cli").join("sentry-cli.cjs");
    let folders = [
        sentry.clone(),
        distributions.clone(),
        release.parent().unwrap_or(release).to_path_buf(),
        release.to_path_buf(),
        release.join("desktop"),
        release.join("cli"),
    ];
    if !folders.iter().all(|dir| plain(dir, true)) || !plain(&exe, false) || !plain(&script, false)
    {
        return if exe.exists() || script.exists() {
            Err(MISPLACED.into())
        } else {
            Ok(None)
        };
    }
    Ok(Some(Install {
        cli: Cli {
            program: exe.clone(),
            leading: vec![script],
        },
        open: Opener::Windows(exe),
    }))
}

fn locate() -> Result<Option<Install>, String> {
    if cfg!(target_os = "macos") {
        return mac_install();
    }
    if cfg!(windows) {
        let local = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .ok_or("Sentry's installation couldn't be read.")?;
        return windows_install(&local);
    }
    Err("Setting up Sentry from Arthur is available on macOS and Windows.".into())
}

fn handle(request: Request) -> Result<State, String> {
    let Some(install) = locate()? else {
        return Ok(State::empty(false));
    };
    if matches!(request, Request::Open) {
        if !install.open.open() {
            return Err("Sentry couldn't be opened.".into());
        }
        return wait_until_running(&install.cli, STARTUP);
    }
    apply(&install.cli, request)
}

/// A freshly started Sentry takes a while to open its command channel.
fn wait_until_running(cli: &Cli, patience: Duration) -> Result<State, String> {
    let deadline = Instant::now() + patience;
    loop {
        let state = load(cli)?;
        if state.running || Instant::now() >= deadline {
            return Ok(state);
        }
        std::thread::sleep(Duration::from_millis(750));
    }
}

#[tauri::command]
pub async fn sentry_setup(request: Request) -> Result<State, String> {
    tauri::async_runtime::spawn_blocking(move || handle(request))
        .await
        .map_err(|_| "Sentry couldn't complete that.".to_string())?
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::fs;

    const SECRET: &str = "synthetic-key-0123456789";

    /// A stand-in for Sentry's CLI: records every argument list and standard input, and answers
    /// like Sentry does.
    fn fake(running: bool) -> (tempfile::TempDir, Cli) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().display().to_string();
        let status = r#"{"schemaVersion":1,"ok":true,"data":{"providers":[{"name":"OPENAI_API_KEY","configured":true,"source":"stored","hint":"never shown"},{"name":"DEEPSEEK_API_KEY","configured":false,"source":"unavailable"},{"name":"SENTRY_GLM_MODEL","configured":true,"source":"persisted","hint":"glm-5.3-flash"}]}}"#;
        let body = if running {
            format!(
                "case \"$1 $2\" in\n 'provider status') echo '{status}';;\n 'settings show') echo '{{\"schemaVersion\":1,\"ok\":true,\"data\":{{\"reasoningEffort\":{{\"glm\":\"max\"}}}}}}';;\n 'provider set') if [ \"$4\" = --stdin ]; then cat >> {root}/stdin; fi; echo '{{\"schemaVersion\":1,\"ok\":true,\"data\":{{}}}}';;\n *) echo '{{\"schemaVersion\":1,\"ok\":true,\"data\":{{}}}}';;\nesac"
            )
        } else {
            format!("echo '{{\"schemaVersion\":1,\"ok\":false,\"error\":{{\"code\":\"{NOT_RUNNING}\"}}}}'; exit 3")
        };
        let script = dir.path().join("cli.sh");
        fs::write(&script, format!("echo \"$*\" >> {root}/args\n{body}\n")).unwrap();
        let cli = Cli {
            program: PathBuf::from("/bin/sh"),
            leading: vec![script],
        };
        (dir, cli)
    }

    fn log(dir: &tempfile::TempDir, name: &str) -> String {
        fs::read_to_string(dir.path().join(name)).unwrap_or_default()
    }

    #[test]
    fn loading_reports_keys_and_agents_without_any_secret_value() {
        let (_dir, cli) = fake(true);
        let state = apply(&cli, Request::Load).unwrap();
        assert!(state.running);
        let openai = state
            .keys
            .iter()
            .find(|k| k.name == "OPENAI_API_KEY")
            .unwrap();
        assert!(openai.configured && !openai.unreadable);
        assert!(
            state
                .keys
                .iter()
                .find(|k| k.name == "DEEPSEEK_API_KEY")
                .unwrap()
                .unreadable
        );
        let glm = state.agents.iter().find(|a| a.id == "glm").unwrap();
        assert_eq!(
            (glm.model.as_deref(), glm.effort.as_str()),
            (Some("glm-5.3-flash"), "max")
        );
        assert!(!serde_json::to_string(&state)
            .unwrap()
            .contains("never shown"));
    }

    #[test]
    fn a_key_travels_on_standard_input_only() {
        let (dir, cli) = fake(true);
        let state = apply(
            &cli,
            Request::SetKey {
                name: "OPENAI_API_KEY".into(),
                value: format!("  {SECRET}\n"),
            },
        )
        .unwrap();
        assert_eq!(log(&dir, "stdin"), SECRET);
        assert!(log(&dir, "args").contains("provider set OPENAI_API_KEY --stdin --json"));
        assert!(!log(&dir, "args").contains(SECRET));
        assert!(!serde_json::to_string(&state).unwrap().contains(SECRET));
    }

    #[test]
    fn only_known_names_levels_and_clean_values_reach_sentry() {
        let (dir, cli) = fake(true);
        let refused = [
            Request::SetKey {
                name: "SENTRY_OPENCODE_BINARY".into(),
                value: SECRET.into(),
            },
            Request::SetKey {
                name: "OPENAI_API_KEY".into(),
                value: "two words here".into(),
            },
            Request::ClearKey {
                name: "PATH".into(),
            },
            Request::SetModel {
                agent: "glm".into(),
                model: "--value".into(),
            },
            Request::SetModel {
                agent: "nobody".into(),
                model: "x".into(),
            },
            Request::SetEffort {
                agent: "chatgpt".into(),
                level: "max".into(),
            },
        ];
        for request in refused {
            let message = apply(&cli, request).unwrap_err();
            assert!(!message.contains(SECRET));
        }
        assert_eq!(log(&dir, "args"), "", "nothing was run");
    }

    #[test]
    fn models_effort_and_removal_use_sentrys_own_commands() {
        let (dir, cli) = fake(true);
        apply(
            &cli,
            Request::SetModel {
                agent: "claude".into(),
                model: "claude-opus-5-5".into(),
            },
        )
        .unwrap();
        apply(
            &cli,
            Request::SetEffort {
                agent: "deepseek".into(),
                level: "off".into(),
            },
        )
        .unwrap();
        apply(
            &cli,
            Request::ClearKey {
                name: "OPENCODE_API_KEY".into(),
            },
        )
        .unwrap();
        let args = log(&dir, "args");
        for line in [
            "provider set SENTRY_ANTHROPIC_MODEL --value claude-opus-5-5 --json",
            "settings effort deepseek off --json",
            "provider clear OPENCODE_API_KEY --json",
        ] {
            assert!(args.contains(line), "{line} in {args}");
        }
    }

    #[test]
    fn a_closed_sentry_is_reported_as_not_running_and_a_change_says_to_open_it() {
        let (_dir, cli) = fake(false);
        let state = apply(&cli, Request::Load).unwrap();
        assert!(state.installed && !state.running);
        let message = apply(
            &cli,
            Request::SetKey {
                name: "OPENAI_API_KEY".into(),
                value: SECRET.into(),
            },
        )
        .unwrap_err();
        assert!(message.contains("Open Sentry") && !message.contains(SECRET));
    }

    #[test]
    fn opening_waits_for_sentry_and_gives_up_without_an_error() {
        let (dir, cli) = fake(false);
        let state = wait_until_running(&cli, Duration::from_millis(900)).unwrap();
        assert!(!state.running);
        assert!(log(&dir, "args").lines().count() >= 2, "asked again");
    }
}

#[cfg(test)]
mod windows_install_tests {
    use super::*;
    use std::fs;

    /// Sentry's per-user Windows layout under a stand-in `%LOCALAPPDATA%`.
    fn layout(local: &Path, release: &Path, with_files: bool) {
        let bin = local.join("Sentry").join("bin");
        fs::create_dir_all(&bin).unwrap();
        let launcher = release.join("sentry.ps1");
        fs::write(
            bin.join("release-command.json"),
            format!(
                "\u{feff}{}",
                serde_json::json!({ "launcherPath": launcher.to_str().unwrap() })
            ),
        )
        .unwrap();
        fs::create_dir_all(release.join("desktop")).unwrap();
        fs::create_dir_all(release.join("cli")).unwrap();
        if with_files {
            fs::write(release.join("desktop").join("Sentry.exe"), b"").unwrap();
            fs::write(release.join("cli").join("sentry-cli.cjs"), b"").unwrap();
        }
    }

    fn release_in(local: &Path) -> PathBuf {
        local
            .join("Sentry")
            .join("distributions")
            .join("0c6403a65b49")
            .join("sentry-2.0.5-0c6403a65b49-windows-x64")
    }

    #[test]
    fn the_release_sentry_names_runs_through_its_own_executable() {
        let dir = tempfile::tempdir().unwrap();
        let release = release_in(dir.path());
        layout(dir.path(), &release, true);
        let install = windows_install(dir.path()).unwrap().expect("installed");
        assert_eq!(
            install.cli.program,
            release.join("desktop").join("Sentry.exe")
        );
        assert_eq!(
            install.cli.leading,
            vec![release.join("cli").join("sentry-cli.cjs")]
        );
        assert!(matches!(install.open, Opener::Windows(ref exe) if *exe == install.cli.program));
    }

    #[test]
    fn no_pointer_or_no_program_means_not_installed() {
        let dir = tempfile::tempdir().unwrap();
        assert!(windows_install(dir.path()).unwrap().is_none());
        let release = release_in(dir.path());
        layout(dir.path(), &release, false);
        assert!(windows_install(dir.path()).unwrap().is_none());
    }

    #[test]
    fn a_release_outside_sentrys_distributions_folder_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        for elsewhere in [
            dir.path().join("Elsewhere").join("a").join("b"),
            dir.path()
                .join("Sentry")
                .join("distributions")
                .join("too-shallow"),
            dir.path()
                .join("Sentry")
                .join("releases")
                .join("a")
                .join("b"),
        ] {
            layout(dir.path(), &elsewhere, true);
            assert!(
                windows_install(dir.path()).is_err(),
                "{}",
                elsewhere.display()
            );
        }
    }
}
