//! Graph's own embedding transport, using the shared secure provider credentials.
use std::sync::Arc;
use std::time::Duration;

use serde::Deserialize;
use serde_json::json;

use crate::graph_v2::embedding::{Batch, Failure, Provider};
use crate::graph_v2::project::{EmbeddingIdentity, ExecutionMode};

use super::{ai::AiService, credentials::CredentialSource, http};

const LIMIT: usize = 32 * 1024 * 1024;

pub(crate) struct OpenAiGraph {
    identity: EmbeddingIdentity,
    endpoint: String,
    credentials: Arc<dyn CredentialSource>,
    client: reqwest::Client,
}

#[derive(Deserialize)]
struct Response {
    model: String,
    data: Vec<Item>,
    usage: Option<Usage>,
}

#[derive(Deserialize)]
struct Item {
    index: usize,
    embedding: Vec<f32>,
}

#[derive(Deserialize)]
struct Usage {
    prompt_tokens: u64,
}

impl OpenAiGraph {
    pub(crate) fn for_project(
        ai: &AiService,
        identity: &EmbeddingIdentity,
    ) -> Result<Self, Failure> {
        let credential = ai
            .named_graph_credential(&identity.provider)
            .ok_or(Failure::Unsupported)?;
        Self::with_endpoint(
            identity,
            credential,
            super::embed::DEFAULT_ENDPOINT,
            Duration::from_secs(30),
        )
    }

    fn with_endpoint(
        identity: &EmbeddingIdentity,
        credentials: Arc<dyn CredentialSource>,
        endpoint: &str,
        timeout: Duration,
    ) -> Result<Self, Failure> {
        if identity.mode != ExecutionMode::Cloud
            || identity.provider != "openai"
            || super::graph_embedding::locked_option(identity).is_none()
        {
            return Err(Failure::Unsupported);
        }
        Ok(Self {
            identity: identity.clone(),
            endpoint: endpoint.into(),
            credentials,
            client: http::client(timeout).map_err(|_| Failure::Unavailable)?,
        })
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
        let key = self.credentials.api_key().ok_or(Failure::Credential)?;
        let model = self
            .identity
            .revision
            .as_deref()
            .unwrap_or(&self.identity.model);
        let mut response = self.client.post(&self.endpoint).bearer_auth(key.expose())
            .json(&json!({"model":model,"input":texts,"dimensions":self.identity.dimensions,"encoding_format":"float"}))
            .send().await.map_err(network_error)?;
        match response.status().as_u16() {
            200..=299 => {}
            401 | 403 => return Err(Failure::Credential),
            408 | 504 => return Err(Failure::Timeout),
            404 | 429 | 500..=599 => return Err(Failure::Unavailable),
            _ => return Err(Failure::Rejected),
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(network_error)? {
            if bytes.len().saturating_add(chunk.len()) > LIMIT {
                return Err(Failure::Malformed);
            }
            bytes.extend_from_slice(&chunk);
        }
        let output: Response = serde_json::from_slice(&bytes).map_err(|_| Failure::Malformed)?;
        if output.model != model {
            return Err(Failure::WrongSpace);
        }
        if output.data.is_empty() {
            return Err(Failure::PartialBatch);
        }
        let mut inputs = vec![None; texts.len()];
        for item in output.data {
            let slot = inputs.get_mut(item.index).ok_or(Failure::Malformed)?;
            if slot.replace(item.embedding).is_some() {
                return Err(Failure::Malformed);
            }
        }
        Ok(Batch {
            provider: "openai".into(),
            model: self.identity.model.clone(),
            model_revision: self.identity.revision.as_ref().map(|_| output.model),
            inputs,
            input_tokens: output.usage.map(|usage| usage.prompt_tokens),
        })
    }
}

fn network_error(error: reqwest::Error) -> Failure {
    if error.is_timeout() {
        Failure::Timeout
    } else {
        Failure::Interrupted
    }
}

impl Provider for OpenAiGraph {
    fn identity(&self) -> &EmbeddingIdentity {
        &self.identity
    }

    fn embed<'a>(
        &'a self,
        texts: &'a [String],
    ) -> crate::async_util::BoxFuture<'a, Result<Batch, Failure>> {
        Box::pin(self.request(texts))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::credentials::ApiKey;
    use crate::recall::testing::run;
    use crate::test_support::serve_once;

    struct FixtureKey;
    impl CredentialSource for FixtureKey {
        fn api_key(&self) -> Option<ApiKey> {
            ApiKey::parse("fixture-key")
        }
    }

    #[test]
    fn graph_http_checks_reported_model_usage_and_partial_slots() {
        let identity =
            super::super::graph_embedding::OPTIONS[2].identity("2026-11-16T00:00:00Z".into());
        let body = json!({"model":identity.model,"data":[{"index":1,"embedding":vec![1.0;1536]}],"usage":{"prompt_tokens":11}}).to_string();
        let (endpoint, observed) = serve_once("/v1/embeddings", "200 OK", body);
        let adapter = OpenAiGraph::with_endpoint(
            &identity,
            Arc::new(FixtureKey),
            &endpoint,
            Duration::from_secs(2),
        )
        .unwrap();
        let batch = run(adapter.embed(&["first".into(), "second".into()])).unwrap();
        assert_eq!(batch.input_tokens, Some(11));
        assert!(batch.inputs[0].is_none());
        assert_eq!(batch.inputs[1].as_ref().unwrap().len(), 1536);
        let request = String::from_utf8(observed.recv().unwrap()).unwrap();
        assert!(request.contains("1536"));
        assert!(request.contains("text-embedding-3-small"));
    }
}

#[cfg(test)]
mod acceptance {
    use super::*;
    use crate::providers::credentials::FileCredentialSource;
    use crate::recall::testing::{run, Lab};
    use crate::storage::graph_v2_index::IndexBudget;
    use std::sync::atomic::AtomicBool;

    #[test]
    #[ignore = "billable; requires explicit cloud authorization, key file, rate and cost ceiling"]
    fn graph_live_openai_acceptance() {
        assert_eq!(
            std::env::var("ARTHUR_GRAPH_LIVE_ACCEPT").as_deref(),
            Ok("authorized")
        );
        let limit = std::env::var("ARTHUR_GRAPH_LIVE_MAX_MICROUSD")
            .unwrap()
            .parse::<u64>()
            .unwrap();
        let rate = std::env::var("ARTHUR_GRAPH_LIVE_RATE")
            .unwrap()
            .parse::<u64>()
            .unwrap();
        assert!(limit > 0 && rate > 0);
        let key_file = std::env::var("ARTHUR_GRAPH_LIVE_KEY_FILE").unwrap();
        let identity =
            super::super::graph_embedding::OPTIONS[2].identity("2026-11-16T00:00:00Z".into());
        let adapter = OpenAiGraph::with_endpoint(
            &identity,
            Arc::new(FileCredentialSource::new(key_file.into())),
            crate::providers::embed::DEFAULT_ENDPOINT,
            Duration::from_secs(30),
        )
        .unwrap();
        let lab = Lab::new();
        let project = lab
            .store
            .create_graph_project("Isolated live acceptance", &identity, true)
            .unwrap();
        let object = lab.object(
            &project.id,
            "note",
            "Synthetic Graph test",
            "The offline checkout requires a signed receipt.",
        );
        let report = run(lab.store.reconcile_graph_index(
            &project.id,
            "",
            &adapter,
            &IndexBudget {
                max_objects: 1,
                max_requests: 1,
                max_input_tokens: 256,
                max_cost_microusd: Some(limit),
                rate: Some(rate),
            },
            &AtomicBool::new(false),
        ))
        .unwrap();
        assert_eq!(report.ready, 1);
        assert_eq!(report.requests, 1);
        assert!(report.reported_tokens > 0);
        assert!(report.cost_microusd.is_some_and(|cost| cost <= limit));
        let search = lab
            .store
            .discover_graph_candidates(
                &project.id,
                &object,
                &Default::default(),
                &AtomicBool::new(false),
            )
            .unwrap();
        assert_eq!(search.missing_vectors, 0);
        assert!(search.candidates.is_empty());
    }
}
