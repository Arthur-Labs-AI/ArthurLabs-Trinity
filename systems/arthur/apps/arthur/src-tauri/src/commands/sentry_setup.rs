//! Setting up the models of the local Sentry app from Arthur Trinity.
//!
//! Sentry owns its provider keys. Arthur only forwards what a person types to Sentry's own CLI
//! (inside `Sentry.app`), a secret always on standard input, and never stores, logs or reads one back.
//! Before anything is run, `Sentry.app` must carry the expected developer signature.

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
    let mut child = Command::new(&cli.program)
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

fn handle(request: Request) -> Result<State, String> {
    if !cfg!(target_os = "macos") {
        return Err("Setting up Sentry from Arthur is available on macOS only for now.".into());
    }
    let app = Path::new(APP);
    let script = app.join("Contents/Resources/cli/sentry-cli.cjs");
    if !script.is_file() {
        return Ok(State::empty(false));
    }
    if !verified(app) {
        return Err("Sentry.app's signature couldn't be verified, so Arthur won't use it.".into());
    }
    if matches!(request, Request::Open) {
        let opened = Command::new("/usr/bin/open")
            .args(["-b", BUNDLE_ID])
            .status()
            .is_ok_and(|status| status.success());
        if !opened {
            return Err("Sentry couldn't be opened.".into());
        }
    }
    let cli = Cli {
        program: app.join("Contents/MacOS/Sentry"),
        leading: vec![script],
    };
    if matches!(request, Request::Open) {
        return wait_until_running(&cli, STARTUP);
    }
    apply(&cli, request)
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
