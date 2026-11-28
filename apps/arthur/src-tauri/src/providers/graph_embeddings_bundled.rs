//! Mac App Store Qwen embeddings. The model and native inference code are bundled.
use std::io::Read;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use llama_cpp_2::{
    context::params::{LlamaContextParams, LlamaPoolingType},
    llama_backend::LlamaBackend,
    llama_batch::LlamaBatch,
    model::{params::LlamaModelParams, LlamaModel},
};
use ring::digest::{Context, SHA256};

use crate::async_util::BoxFuture;
use crate::graph_v2::embedding::{normalize, Batch, Failure, Provider};
use crate::graph_v2::project::{Availability, EmbeddingIdentity};

pub(crate) const WEIGHTS_FILENAME: &str = "qwen3-embedding-0.6b.gguf";
const WEIGHTS_BYTES: u64 = 639_150_592;
const WEIGHTS_SHA256: [u8; 32] = [
    0x06, 0x50, 0x7c, 0x7b, 0x42, 0x68, 0x84, 0x69, 0xc4, 0xe7, 0x29, 0x8b, 0x0a, 0x1e, 0x16, 0xde,
    0xff, 0x06, 0xca, 0xf2, 0x91, 0xcf, 0x0a, 0x5b, 0x27, 0x8c, 0x30, 0x82, 0x49, 0xc3, 0xe4, 0x39,
];
// Distinct from the external runtime: a project may not mix vectors from the two implementations.
pub(super) const REVISION: &str =
    "llama161-sha256:06507c7b42688469c4e7298b0a1e16deff06caf291cf0a5b278c308249c3e439";
static BACKEND: OnceLock<Result<LlamaBackend, Failure>> = OnceLock::new();

pub(crate) struct BundledModel {
    path: PathBuf,
    loaded: Mutex<Option<LlamaModel>>,
}

impl BundledModel {
    pub(crate) fn new(path: PathBuf) -> Self {
        Self {
            path,
            loaded: Mutex::new(None),
        }
    }

    // A catalog read does not hash the file, initialize native inference, or
    // wait for an existing verification. Selecting the model still does all three.
    pub(crate) fn catalog_availability(&self) -> Availability {
        match self.path.metadata() {
            Ok(info) if info.is_file() && info.len() == WEIGHTS_BYTES => Availability::Unchecked,
            Ok(_) => Availability::Unavailable,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                Availability::NotConfigured
            }
            Err(_) => Availability::Unavailable,
        }
    }

    fn with_model<T>(
        &self,
        work: impl FnOnce(&LlamaBackend, &LlamaModel) -> Result<T, Failure>,
    ) -> Result<T, Failure> {
        let mut loaded = self.loaded.lock().map_err(|_| Failure::Unavailable)?;
        let backend = BACKEND
            .get_or_init(|| {
                let mut backend = LlamaBackend::init().map_err(|_| Failure::Unavailable)?;
                backend.void_logs();
                Ok(backend)
            })
            .as_ref()
            .map_err(|error| *error)?;
        if loaded.is_none() {
            verify_weights(&self.path)?;
            let model =
                LlamaModel::load_from_file(backend, &self.path, &LlamaModelParams::default())
                    .map_err(|_| Failure::Unavailable)?;
            *loaded = Some(model);
        }
        work(backend, loaded.as_ref().ok_or(Failure::Unavailable)?)
    }

    pub(crate) async fn verify(self: Arc<Self>) -> Availability {
        let availability = self.catalog_availability();
        if availability != Availability::Unchecked {
            return availability;
        }
        match tokio::task::spawn_blocking(move || self.with_model(|_, _| Ok(()))).await {
            Ok(Ok(())) => Availability::Available,
            _ => Availability::Unavailable,
        }
    }
}

fn verify_weights(path: &Path) -> Result<(), Failure> {
    let mut file = std::fs::File::open(path).map_err(|_| Failure::Unavailable)?;
    if file.metadata().map_err(|_| Failure::Unavailable)?.len() != WEIGHTS_BYTES {
        return Err(Failure::WrongSpace);
    }
    let mut digest = Context::new(&SHA256);
    let mut buffer = vec![0; 1024 * 1024];
    loop {
        let count = file.read(&mut buffer).map_err(|_| Failure::Unavailable)?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
    }
    if digest.finish().as_ref() != WEIGHTS_SHA256 {
        return Err(Failure::WrongSpace);
    }
    Ok(())
}

pub(crate) struct BundledGraph {
    identity: EmbeddingIdentity,
    model: Arc<BundledModel>,
}

impl BundledGraph {
    pub(crate) fn for_project(
        identity: &EmbeddingIdentity,
        model: Arc<BundledModel>,
    ) -> Result<Self, Failure> {
        if identity.revision.as_deref() != Some(REVISION)
            || super::graph_embedding::locked_option(identity).is_none()
        {
            return Err(Failure::Unsupported);
        }
        Ok(Self {
            identity: identity.clone(),
            model,
        })
    }
}

impl Provider for BundledGraph {
    fn identity(&self) -> &EmbeddingIdentity {
        &self.identity
    }

    fn embed<'a>(&'a self, texts: &'a [String]) -> BoxFuture<'a, Result<Batch, Failure>> {
        Box::pin(async move {
            if texts.is_empty()
                || texts.len() > 32
                || texts
                    .iter()
                    .any(|text| text.trim().is_empty() || text.len() > 8192)
            {
                return Err(Failure::Malformed);
            }
            let model = self.model.clone();
            let texts = texts.to_vec();
            let dimensions = self.identity.dimensions as usize;
            let encoded = tokio::task::spawn_blocking(move || {
                model.with_model(|backend, model| encode(backend, model, &texts, dimensions))
            })
            .await
            .map_err(|_| Failure::Interrupted)??;
            Ok(Batch {
                provider: self.identity.provider.clone(),
                model: self.identity.model.clone(),
                model_revision: self.identity.revision.clone(),
                inputs: encoded.inputs,
                input_tokens: Some(encoded.input_tokens),
            })
        })
    }
}

struct EncodedEmbeddings {
    inputs: Vec<Option<Vec<f32>>>,
    input_tokens: u64,
}

fn encode(
    backend: &LlamaBackend,
    model: &LlamaModel,
    texts: &[String],
    dimensions: usize,
) -> Result<EncodedEmbeddings, Failure> {
    let vocabulary = model.vocab();
    let sequences: Vec<_> = texts
        .iter()
        .map(|text| vocabulary.tokenize(text.as_bytes(), true, false))
        .collect();
    let longest = sequences.iter().map(Vec::len).max().unwrap_or(0);
    if longest == 0 || longest > 8192 || sequences.iter().any(Vec::is_empty) {
        return Err(Failure::Malformed);
    }
    let threads = std::thread::available_parallelism()
        .map(|n| n.get().min(4) as i32)
        .unwrap_or(1);
    let params = LlamaContextParams::default()
        .with_embeddings(true)
        .with_pooling_type(LlamaPoolingType::Last)
        .with_n_ctx(NonZeroU32::new(longest as u32))
        .with_n_batch(longest as u32)
        .with_n_ubatch(longest as u32)
        .with_n_threads(threads)
        .with_n_threads_batch(threads);
    let mut context = model
        .new_context(backend, params)
        .map_err(|_| Failure::Unavailable)?;
    let mut batch = LlamaBatch::new(longest, 1);
    let mut vectors = Vec::with_capacity(sequences.len());
    let mut tokens = 0;
    for sequence in sequences {
        batch.clear();
        context.clear_kv_cache();
        batch
            .add_sequence(&sequence, 0, false)
            .map_err(|_| Failure::Malformed)?;
        context
            .decode(&mut batch)
            .map_err(|_| Failure::Unavailable)?;
        let output = context
            .embeddings_seq_ith(0)
            .map_err(|_| Failure::WrongDimension)?;
        vectors.push(Some(normalize(output.to_vec(), dimensions)?));
        tokens += sequence.len() as u64;
    }
    Ok(EncodedEmbeddings {
        inputs: vectors,
        input_tokens: tokens,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::graph_embedding::OPTIONS;
    use crate::recall::testing::{run, Lab};
    use crate::storage::graph_v2_index::IndexBudget;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn catalog_lists_weights_without_verifying_them() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(WEIGHTS_FILENAME);
        let model = Arc::new(BundledModel::new(path.clone()));
        assert_eq!(model.catalog_availability(), Availability::NotConfigured);

        let file = std::fs::File::create(path).unwrap();
        assert_eq!(model.catalog_availability(), Availability::Unavailable);
        file.set_len(WEIGHTS_BYTES).unwrap();
        assert_eq!(model.catalog_availability(), Availability::Unchecked);
        assert_eq!(run(model.verify()), Availability::Unavailable);
    }

    #[test]
    fn the_store_does_not_use_the_ollama_vector_space() {
        let mut identity = OPTIONS[0].identity("2026-11-27T00:00:00Z".into());
        identity.revision =
            Some("sha256:ac6da0dfba84a81fdbfbaf330198c33cd77c4cdfc53e8bc50eb581914a15621d".into());
        let model = Arc::new(BundledModel::new(PathBuf::new()));
        assert!(matches!(
            BundledGraph::for_project(&identity, model),
            Err(Failure::Unsupported)
        ));
    }

    #[test]
    #[ignore = "requires prepare-mac-models.mjs to stage the pinned bundle resource"]
    fn indexes_a_bilingual_project_with_the_bundled_model() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target/store-models")
            .join(WEIGHTS_FILENAME);
        let model = Arc::new(BundledModel::new(path));
        assert_eq!(run(model.clone().verify()), Availability::Available);
        let identity = OPTIONS[0].identity("2026-11-27T00:00:00Z".into());
        let provider = BundledGraph::for_project(&identity, model).unwrap();
        let long_input = "Мисъл и идея. ".repeat(300);
        let batch = run(provider.embed(&[long_input])).unwrap();
        assert!(batch.input_tokens.unwrap() > 512);
        assert_eq!(batch.inputs[0].as_ref().unwrap().len(), 1024);
        let lab = Lab::new();
        let project = lab
            .store
            .create_graph_project("Local embeddings", &identity, false)
            .unwrap();
        lab.object(
            &project.id,
            "idea",
            "Синхронизация",
            "Телефонът записва идеи и ги изпраща към компютъра.",
        );
        lab.object(
            &project.id,
            "idea",
            "Desktop sync",
            "The phone records ideas and sends them to the computer.",
        );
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
}
