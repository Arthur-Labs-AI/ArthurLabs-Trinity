//! A bounded check that a credential works for a capability, without spending tokens or audio.
//!
//! It asks the provider to describe each model the capability uses (`GET /models/{id}`). That authenticates the key and shows
//! whether the account can see the model, and it costs nothing: no completion, no recording, no embedding is requested.

use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

use super::credentials::ApiKey;
use super::http;

const TIMEOUT: Duration = Duration::from_secs(12);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ProbeOutcome {
    /// The provider accepted the credential and can see every model.
    Connected,
    /// The provider rejected the credential.
    InvalidCredential,
    /// The provider could not be reached (offline, timeout, provider outage).
    Unreachable,
    /// The credential works but this account cannot use the model, or the provider is rate limiting it.
    Unavailable,
    /// There is no credential to test.
    NotConfigured,
}

pub async fn probe_models(api_base: &str, key: &ApiKey, models: &[&str]) -> ProbeOutcome {
    let Ok(client) = http::client(TIMEOUT) else {
        return ProbeOutcome::Unreachable;
    };
    for model in models {
        let url = format!("{}/models/{}", api_base.trim_end_matches('/'), model);
        let status = match client.get(url).bearer_auth(key.expose()).send().await {
            Ok(response) => response.status().as_u16(),
            Err(_) => return ProbeOutcome::Unreachable,
        };
        match classify(status) {
            ProbeOutcome::Connected => {}
            other => return other,
        }
    }
    ProbeOutcome::Connected
}

/// Go authenticates and exposes the subscription meters at /usage. Its model
/// catalog is a list, so a per-model lookup can return 404 for a valid model.
pub async fn probe_opencode_go(api_base: &str, key: &ApiKey, model: &str) -> ProbeOutcome {
    let Ok(client) = http::client(TIMEOUT) else {
        return ProbeOutcome::Unreachable;
    };
    let base = api_base.trim_end_matches('/');
    let usage = match get_metadata(&client, &format!("{base}/usage"), key).await {
        Ok(usage) => usage,
        Err(outcome) => return outcome,
    };
    for window in ["rolling", "weekly", "monthly"] {
        match usage["usage"][window]["status"].as_str() {
            Some("ok") => {}
            Some("rate-limited") => return ProbeOutcome::Unavailable,
            _ => return ProbeOutcome::Unreachable,
        }
    }
    let catalog = match get_metadata(&client, &format!("{base}/models"), key).await {
        Ok(catalog) => catalog,
        Err(outcome) => return outcome,
    };
    match catalog["data"].as_array() {
        Some(models)
            if models
                .iter()
                .any(|entry| entry["id"].as_str() == Some(model)) =>
        {
            ProbeOutcome::Connected
        }
        Some(_) => ProbeOutcome::Unavailable,
        None => ProbeOutcome::Unreachable,
    }
}

async fn get_metadata(
    client: &reqwest::Client,
    url: &str,
    key: &ApiKey,
) -> Result<Value, ProbeOutcome> {
    let mut response = client
        .get(url)
        .bearer_auth(key.expose())
        .header("User-Agent", "ArthurStudio/0.1")
        .send()
        .await
        .map_err(|_| ProbeOutcome::Unreachable)?;
    let outcome = classify(response.status().as_u16());
    if outcome != ProbeOutcome::Connected {
        return Err(outcome);
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| ProbeOutcome::Unreachable)?
    {
        if bytes.len().saturating_add(chunk.len()) > 1024 * 1024 {
            return Err(ProbeOutcome::Unreachable);
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| ProbeOutcome::Unreachable)
}

fn classify(status: u16) -> ProbeOutcome {
    match status {
        200..=299 => ProbeOutcome::Connected,
        401 => ProbeOutcome::InvalidCredential,
        403 | 404 | 429 => ProbeOutcome::Unavailable,
        _ => ProbeOutcome::Unreachable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// A one-shot local HTTP server answering each connection with the next status. Returns the base URL and the request lines seen.
    fn serve(statuses: Vec<u16>) -> (String, std::sync::mpsc::Receiver<String>) {
        serve_metadata(statuses.into_iter().map(|status| (status, "{}")).collect())
    }

    fn serve_metadata(
        replies: Vec<(u16, &'static str)>,
    ) -> (String, std::sync::mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for (status, body) in replies {
                let Ok((mut stream, _)) = listener.accept() else {
                    return;
                };
                let mut buffer = [0u8; 4096];
                let read = stream.read(&mut buffer).unwrap_or(0);
                let _ = tx.send(String::from_utf8_lossy(&buffer[..read]).to_string());
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        (base, rx)
    }

    fn run<F: std::future::Future>(future: F) -> F::Output {
        tauri::async_runtime::block_on(future)
    }

    fn key() -> ApiKey {
        ApiKey::parse("sk-test-probe").unwrap()
    }

    #[test]
    fn open_code_uses_usage_and_catalog_without_sending_inference() {
        let model = "muse-spark-1.3-contributor";
        let usage = r#"{"usage":{"rolling":{"status":"ok"},"weekly":{"status":"ok"},"monthly":{"status":"ok"}}}"#;
        let (base, seen) = serve_metadata(vec![
            (200, usage),
            (200, r#"{"data":[{"id":"muse-spark-1.3-contributor"}]}"#),
        ]);
        assert_eq!(
            run(probe_opencode_go(&base, &key(), model)),
            ProbeOutcome::Connected
        );
        assert!(seen.recv().unwrap().starts_with("GET /usage "));
        assert!(seen.recv().unwrap().starts_with("GET /models "));

        let (base, _) = serve_metadata(vec![(200, usage), (200, r#"{"data":[]}"#)]);
        assert_eq!(
            run(probe_opencode_go(&base, &key(), model)),
            ProbeOutcome::Unavailable
        );
        let (base, _) = serve_metadata(vec![(
            200,
            r#"{"usage":{"rolling":{"status":"rate-limited"}}}"#,
        )]);
        assert_eq!(
            run(probe_opencode_go(&base, &key(), model)),
            ProbeOutcome::Unavailable
        );
    }

    #[test]
    fn a_known_model_is_connected_and_the_request_is_a_free_metadata_get() {
        let (base, seen) = serve(vec![200]);
        assert_eq!(
            run(probe_models(&base, &key(), &["gpt-4o-transcribe"])),
            ProbeOutcome::Connected
        );
        let request = seen.recv().unwrap();
        assert!(
            request.starts_with("GET /models/gpt-4o-transcribe "),
            "{request}"
        );
        assert!(request
            .to_lowercase()
            .contains("authorization: bearer sk-test-probe"));
    }

    #[test]
    fn every_model_is_checked_and_the_first_problem_wins() {
        let (base, _) = serve(vec![200, 404]);
        assert_eq!(
            run(probe_models(&base, &key(), &["a", "b"])),
            ProbeOutcome::Unavailable
        );
    }

    #[test]
    fn statuses_map_to_outcomes() {
        assert_eq!(classify(401), ProbeOutcome::InvalidCredential);
        assert_eq!(classify(403), ProbeOutcome::Unavailable);
        assert_eq!(classify(429), ProbeOutcome::Unavailable);
        assert_eq!(classify(503), ProbeOutcome::Unreachable);
    }

    #[test]
    fn a_closed_port_is_unreachable() {
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        assert_eq!(
            run(probe_models(
                &format!("http://127.0.0.1:{port}"),
                &key(),
                &["m"]
            )),
            ProbeOutcome::Unreachable
        );
    }
}
