//! Local graph embeddings through a loopback-only Ollama connection.
use std::time::Duration;

use serde::Deserialize;
use serde_json::json;

use crate::async_util::BoxFuture;
use crate::graph_v2::embedding::{Batch, Failure, Provider};
use crate::graph_v2::project::{Availability, EmbeddingIdentity, ExecutionMode};

pub(super) const REVISION: &str =
    "sha256:ac6da0dfba84a81fdbfbaf330198c33cd77c4cdfc53e8bc50eb581914a15621d";
const MODEL_TAG: &str = "qwen3-embedding:0.6b";
const LOOPBACK: &str = "http://127.0.0.1:11434";
const RESPONSE_LIMIT: usize = 8 * 1024 * 1024;

pub(crate) struct LocalGraph {
    identity: EmbeddingIdentity,
    endpoint: String,
    client: reqwest::Client,
}

#[derive(Deserialize)]
struct Tags {
    models: Vec<Tag>,
}

#[derive(Deserialize)]
struct Tag {
    name: String,
    digest: String,
}

#[derive(Deserialize)]
struct Output {
    model: String,
    embeddings: Vec<Vec<f32>>,
    prompt_eval_count: Option<u64>,
}

impl LocalGraph {
    pub(crate) fn for_project(identity: &EmbeddingIdentity) -> Result<Self, Failure> {
        Self::with_endpoint(identity, LOOPBACK)
    }

    fn with_endpoint(identity: &EmbeddingIdentity, endpoint: &str) -> Result<Self, Failure> {
        if !supported(identity) || super::graph_embedding::locked_option(identity).is_none() {
            return Err(Failure::Unsupported);
        }
        let client = reqwest::Client::builder()
            .no_proxy()
            .connect_timeout(Duration::from_secs(2))
            .timeout(Duration::from_secs(90))
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .build()
            .map_err(|_| Failure::Unavailable)?;
        Ok(Self {
            identity: identity.clone(),
            endpoint: endpoint.into(),
            client,
        })
    }

    pub(crate) async fn availability(&self) -> Availability {
        let response = self
            .client
            .get(format!("{}/api/tags", self.endpoint))
            .timeout(Duration::from_secs(3))
            .send()
            .await;
        let Ok(response) = response else {
            return Availability::Unreachable;
        };
        let Ok(tags) = decode::<Tags>(response, 512 * 1024).await else {
            return Availability::Unavailable;
        };
        match tags.models.iter().find(|tag| tag.name == MODEL_TAG) {
            Some(tag)
                if tag.digest.strip_prefix("sha256:").unwrap_or(&tag.digest) == &REVISION[7..] =>
            {
                Availability::Available
            }
            Some(_) => Availability::Unavailable,
            None => Availability::NotConfigured,
        }
    }

    async fn request(&self, texts: &[String]) -> Result<Batch, Failure> {
        if texts.is_empty()
            || texts.len() > 32
            || texts
                .iter()
                .any(|text| text.trim().is_empty() || text.len() > 8192)
        {
            return Err(Failure::Malformed);
        }
        // Check the exact weights before sending project text. A changed tag must not mix vector spaces.
        match self.availability().await {
            Availability::Available => (),
            Availability::Unavailable => return Err(Failure::WrongSpace),
            _ => return Err(Failure::Unavailable),
        }
        let response = self.client.post(format!("{}/api/embed", self.endpoint))
            .json(&json!({"model": MODEL_TAG, "input": texts, "truncate": false, "dimensions": self.identity.dimensions}))
            .send().await.map_err(|error| {
                if error.is_timeout() { Failure::Timeout } else { Failure::Interrupted }
            })?;
        let output: Output = decode(response, RESPONSE_LIMIT).await?;
        if output.model != MODEL_TAG {
            return Err(Failure::WrongSpace);
        }
        if output.embeddings.len() != texts.len() {
            return Err(Failure::PartialBatch);
        }
        if output.embeddings.iter().any(|vector| {
            vector.len() != self.identity.dimensions as usize
                || !vector.iter().all(|value| value.is_finite())
        }) {
            return Err(Failure::Malformed);
        }
        Ok(Batch {
            provider: self.identity.provider.clone(),
            model: self.identity.model.clone(),
            model_revision: self.identity.revision.clone(),
            inputs: output.embeddings.into_iter().map(Some).collect(),
            input_tokens: output.prompt_eval_count,
        })
    }
}

pub(crate) fn supported(identity: &EmbeddingIdentity) -> bool {
    cfg!(any(
        target_os = "macos",
        target_os = "linux",
        target_os = "windows"
    )) && identity.mode == ExecutionMode::Local
        && identity.revision.as_deref() == Some(REVISION)
}

async fn decode<T: serde::de::DeserializeOwned>(
    mut response: reqwest::Response,
    limit: usize,
) -> Result<T, Failure> {
    if !response.status().is_success() {
        return Err(Failure::Unavailable);
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| Failure::Interrupted)? {
        if bytes.len().saturating_add(chunk.len()) > limit {
            return Err(Failure::Malformed);
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| Failure::Malformed)
}

impl Provider for LocalGraph {
    fn identity(&self) -> &EmbeddingIdentity {
        &self.identity
    }

    fn embed<'a>(&'a self, texts: &'a [String]) -> BoxFuture<'a, Result<Batch, Failure>> {
        Box::pin(self.request(texts))
    }
}

#[cfg(all(
    test,
    any(target_os = "macos", target_os = "linux", target_os = "windows")
))]
mod tests {
    use super::*;
    use crate::providers::graph_embedding::OPTIONS;
    use crate::recall::testing::run;
    use crate::test_support::{serve_once, serve_sequence};

    fn identity() -> EmbeddingIdentity {
        OPTIONS[0].identity("2026-11-27T00:00:00Z".into())
    }

    fn tags(digest: &str) -> String {
        json!({"models": [{"name": MODEL_TAG, "digest": digest}]}).to_string()
    }

    #[test]
    fn sends_the_batch_only_to_loopback_and_needs_no_key() {
        let identity = identity();
        let (endpoint, seen) = serve_sequence(
            "",
            vec![
                ("200 OK", tags(&REVISION[7..])),
                (
                    "200 OK",
                    json!({
                        "model": MODEL_TAG,
                        "embeddings": [vec![0.1_f32; 1024], vec![0.2_f32; 1024]],
                        "prompt_eval_count": 12,
                    })
                    .to_string(),
                ),
            ],
        );
        let adapter = LocalGraph::with_endpoint(&identity, &endpoint).unwrap();
        let result = run(adapter.embed(&["Тестова идея".into(), "A test idea".into()])).unwrap();
        assert_eq!(result.model_revision, identity.revision);
        assert_eq!(result.inputs[0].as_ref().unwrap()[0], 0.1);
        assert_eq!(result.inputs[1].as_ref().unwrap()[0], 0.2);
        assert_eq!(result.input_tokens, Some(12));
        let metadata = String::from_utf8(seen.recv().unwrap()).unwrap();
        assert!(metadata.starts_with("GET /api/tags "));
        assert!(!metadata.contains("Тестова"));
        let request = String::from_utf8(seen.recv().unwrap()).unwrap();
        assert!(request.starts_with("POST /api/embed "));
        assert!(!request.to_ascii_lowercase().contains("authorization:"));
        let (_, body) = request.split_once("\r\n\r\n").unwrap();
        let body: serde_json::Value = serde_json::from_str(body).unwrap();
        assert_eq!(body["input"], json!(["Тестова идея", "A test idea"]));
        assert_eq!(body["truncate"], false);
    }

    #[test]
    fn a_changed_model_digest_stops_before_project_text_is_sent() {
        let (endpoint, seen) = serve_once("", "200 OK", tags("wrong"));
        let adapter = LocalGraph::with_endpoint(&identity(), &endpoint).unwrap();
        assert!(matches!(
            run(adapter.embed(&["private text".into()])),
            Err(Failure::WrongSpace)
        ));
        let request = String::from_utf8(seen.recv().unwrap()).unwrap();
        assert!(request.starts_with("GET /api/tags "));
        assert!(!request.contains("private text"));
    }

    #[test]
    #[ignore = "requires the pinned model installed in local Ollama"]
    fn indexes_a_bilingual_project_with_the_real_local_model() {
        use crate::recall::testing::Lab;
        use crate::storage::graph_v2_index::IndexBudget;
        use std::sync::atomic::AtomicBool;

        let lab = Lab::new();
        let identity = identity();
        let provider = LocalGraph::for_project(&identity).unwrap();
        assert_eq!(run(provider.availability()), Availability::Available);
        let project = lab
            .store
            .create_graph_project("Local embeddings", &identity, false)
            .unwrap();
        for (title, body) in [
            (
                "Синхронизация",
                "Телефонът записва идеи и ги изпраща към компютъра.",
            ),
            (
                "Desktop sync",
                "The phone records ideas and sends them to the computer.",
            ),
        ] {
            lab.object(&project.id, "idea", title, body);
        }
        let report = run(lab.store.reconcile_graph_index(
            &project.id,
            "",
            &provider,
            &IndexBudget {
                max_objects: 2,
                max_requests: 4,
                max_input_tokens: 100_000,
                max_cost_microusd: None,
                rate: None,
            },
            &AtomicBool::new(false),
        ))
        .unwrap();
        assert_eq!(report.ready, 2, "{report:?}");
        assert!(report.failures.is_empty() && !report.partial, "{report:?}");
        assert_eq!(report.cost_microusd, Some(0));
    }

    #[test]
    fn wrong_dimensions_and_partial_batches_are_rejected() {
        for (embeddings, expected) in [
            (vec![vec![1.0_f32]], Failure::Malformed),
            (vec![], Failure::PartialBatch),
        ] {
            let (endpoint, _seen) = serve_sequence(
                "",
                vec![
                    ("200 OK", tags(REVISION)),
                    (
                        "200 OK",
                        json!({"model": MODEL_TAG, "embeddings": embeddings}).to_string(),
                    ),
                ],
            );
            let adapter = LocalGraph::with_endpoint(&identity(), &endpoint).unwrap();
            assert!(
                matches!(run(adapter.embed(&["test".into()])), Err(failure) if failure == expected)
            );
        }
    }
}
