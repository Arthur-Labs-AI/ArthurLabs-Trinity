//! The AI provider service: credentials, capability bindings and the semantic operations the UI is allowed to ask for.
//!
//! There is no operation here that returns a credential. `credential_for` hands native providers a `CredentialSource` that
//! resolves capability -> provider -> secret on every request, so removing or changing a credential takes effect immediately.

use std::path::Path;
use std::sync::Arc;

use serde::Serialize;

use super::ai_config::AiConfigStore;
use super::credentials::{ApiKey, CredentialSource};
use super::probe::{probe_models, ProbeOutcome};
use super::registry::{models, tts_options, Capability, ProviderId};
use super::secrets::{migrate_legacy_file, SecretError, SecretStore};

/// A credential for one capability, resolved at the moment of each request.
struct BoundCredential {
    pinned: Option<ProviderId>,
    capability: Capability,
    config: Arc<AiConfigStore>,
    store: Arc<dyn SecretStore>,
}

impl CredentialSource for BoundCredential {
    fn api_key(&self) -> Option<ApiKey> {
        let configured = self.config.read().provider_for(self.capability);
        if self.pinned.is_some_and(|pinned| pinned != configured) {
            return None;
        }
        self.store.get(configured)
    }

    fn uses_opencode(&self) -> bool {
        self.pinned
            .unwrap_or_else(|| self.config.read().provider_for(self.capability))
            == ProviderId::OpenCode
    }

    fn chat_key(&self) -> Option<(ApiKey, bool)> {
        let provider = self.config.read().provider_for(self.capability);
        if self.pinned.is_some_and(|pinned| pinned != provider) {
            return None;
        }
        self.store
            .get(provider)
            .map(|key| (key, provider == ProviderId::OpenCode))
    }
}

struct NamedGraphCredential {
    provider: ProviderId,
    store: Arc<dyn SecretStore>,
}

impl CredentialSource for NamedGraphCredential {
    fn api_key(&self) -> Option<ApiKey> {
        self.store.get(self.provider)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderView {
    pub id: ProviderId,
    pub name: &'static str,
    /// Whether a credential is stored. The value is never exposed.
    pub has_credential: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CapabilityStatus {
    Ready,
    NeedsCredential,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityView {
    pub capability: Capability,
    pub provider: ProviderId,
    pub provider_name: &'static str,
    /// The models in use, the first being the one to show.
    pub models: Vec<String>,
    pub status: CapabilityStatus,
    /// Only for text-to-speech: the voice in use.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voice: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiConfig {
    pub setup_completed: bool,
    pub default_graph_embedding: Option<crate::graph_v2::project::Selection>,
    pub providers: Vec<ProviderView>,
    pub capabilities: Vec<CapabilityView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderTestResult {
    pub capability: Capability,
    pub outcome: ProbeOutcome,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "code", rename_all = "camelCase")]
pub enum AiError {
    /// The value is not a plausible key. Says nothing about the value itself.
    InvalidCredentialFormat,
    ContributorConsentRequired,
    CredentialRequired,
    ProviderSelectionNotSaved,
    UnknownProvider,
    UnknownCapability,
    UnsupportedVoiceOrModel,
    Storage {
        message: String,
    },
}

impl From<SecretError> for AiError {
    fn from(error: SecretError) -> Self {
        AiError::Storage { message: error.0 }
    }
}

pub struct AiService {
    config: Arc<AiConfigStore>,
    store: Arc<dyn SecretStore>,
    /// Overrides every provider's API base. Tests only.
    api_base: Option<String>,
    #[cfg(all(target_os = "macos", feature = "bundled-models"))]
    bundled_graph_model: Option<Arc<super::graph_embeddings_bundled::BundledModel>>,
}

impl AiService {
    /// `legacy_file` is the credential file earlier builds used; on Android it is moved into the secure store once.
    pub fn new(
        config: AiConfigStore,
        store: Arc<dyn SecretStore>,
        legacy_file: Option<&Path>,
    ) -> Self {
        let config = Arc::new(config);
        let migrated = legacy_file
            .is_some_and(|path| migrate_legacy_file(path, ProviderId::OpenAi, store.as_ref()));
        // An installation that already had a working credential (migrated, or provisioned before Setup existed) is not asked to
        // run first-run Setup. A fresh install has neither a config file nor a credential, so it is.
        let existing = migrated || (!config.read().exists && store.has(ProviderId::OpenAi));
        if existing {
            let _ = config.set_setup_completed(true);
        }
        // Write every setting out explicitly (older files gain the newer ones). Done after the check above, which depends on the file's absence.
        let _ = config.refresh();
        Self {
            config,
            store,
            api_base: None,
            #[cfg(all(target_os = "macos", feature = "bundled-models"))]
            bundled_graph_model: None,
        }
    }

    #[cfg(all(target_os = "macos", feature = "bundled-models"))]
    pub(crate) fn with_bundled_graph_model(mut self, resource_dir: &Path) -> Self {
        use super::graph_embeddings_bundled::{BundledModel, WEIGHTS_FILENAME};
        self.bundled_graph_model = Some(Arc::new(BundledModel::new(
            resource_dir.join("models").join(WEIGHTS_FILENAME),
        )));
        self
    }

    #[cfg(all(target_os = "macos", feature = "bundled-models"))]
    pub(crate) fn bundled_graph_model(
        &self,
    ) -> Option<Arc<super::graph_embeddings_bundled::BundledModel>> {
        self.bundled_graph_model.clone()
    }

    #[cfg(test)]
    fn with_api_base(mut self, base: &str) -> Self {
        self.api_base = Some(base.to_string());
        self
    }

    pub(crate) fn language_provider(&self) -> &'static str {
        self.config.read().provider_for(Capability::Llm).as_str()
    }

    pub(crate) fn named_graph_credential(
        &self,
        provider: &str,
    ) -> Option<Arc<dyn CredentialSource>> {
        Some(Arc::new(NamedGraphCredential {
            provider: ProviderId::parse(provider)?,
            store: self.store.clone(),
        }))
    }

    pub(crate) fn drex_credential(&self) -> Arc<dyn CredentialSource> {
        Arc::new(NamedGraphCredential {
            provider: ProviderId::Drex,
            store: self.store.clone(),
        })
    }

    /// Whether a Drex key is saved. Commands ask this typed question instead of reading the key.
    pub(crate) fn drex_configured(&self) -> bool {
        self.drex_credential().api_key().is_some()
    }

    pub(crate) fn configure_drex(&self, secret: Option<&str>) -> Result<(), AiError> {
        match secret {
            Some(secret) => self.set_credential("drex", secret),
            None => self.delete_credential("drex"),
        }
        .map(|_| ())
    }

    pub fn credential_for(&self, capability: Capability) -> Arc<dyn CredentialSource> {
        Arc::new(BoundCredential {
            pinned: None,
            capability,
            config: self.config.clone(),
            store: self.store.clone(),
        })
    }

    pub(crate) fn evolution_credential(&self) -> Arc<dyn CredentialSource> {
        Arc::new(BoundCredential {
            pinned: Some(self.config.read().provider_for(Capability::Llm)),
            capability: Capability::Llm,
            config: self.config.clone(),
            store: self.store.clone(),
        })
    }

    pub fn snapshot(&self) -> AiConfig {
        let file = self.config.read();
        AiConfig {
            setup_completed: file.setup_completed,
            providers: ProviderId::ALL
                .into_iter()
                .map(|id| ProviderView {
                    id,
                    name: id.display_name(),
                    has_credential: self.store.has(id),
                })
                .collect(),
            capabilities: Capability::ALL
                .into_iter()
                .map(|capability| {
                    let provider = file.provider_for(capability);
                    CapabilityView {
                        capability,
                        provider,
                        provider_name: provider.display_name(),
                        models: if capability == Capability::Tts {
                            vec![file.tts_model()]
                        } else {
                            models(provider, capability)
                                .iter()
                                .map(|m| m.to_string())
                                .collect()
                        },
                        voice: (capability == Capability::Tts).then(|| file.tts_voice()),
                        status: if self.store.has(provider) {
                            CapabilityStatus::Ready
                        } else {
                            CapabilityStatus::NeedsCredential
                        },
                    }
                })
                .collect(),
            default_graph_embedding: file.default_graph_embedding,
        }
    }

    pub fn set_credential(&self, provider: &str, secret: &str) -> Result<AiConfig, AiError> {
        let provider = ProviderId::parse(provider).ok_or(AiError::UnknownProvider)?;
        let key = ApiKey::parse(secret).ok_or(AiError::InvalidCredentialFormat)?;
        self.store.set(provider, &key)?;
        if provider == ProviderId::OpenCode {
            self.config
                .select_language_provider(provider)
                .map_err(|_| AiError::ProviderSelectionNotSaved)?;
        }
        Ok(self.snapshot())
    }

    pub fn select_language_provider(
        &self,
        provider: &str,
        contributor_consent: bool,
    ) -> Result<AiConfig, AiError> {
        let provider = ProviderId::parse(provider)
            .filter(|provider| provider.supports(Capability::Llm))
            .ok_or(AiError::UnknownProvider)?;
        if provider == ProviderId::OpenCode && !contributor_consent {
            return Err(AiError::ContributorConsentRequired);
        }
        if !self.store.has(provider) {
            return Err(AiError::CredentialRequired);
        }
        self.config
            .select_language_provider(provider)
            .map_err(|_| AiError::ProviderSelectionNotSaved)?;
        Ok(self.snapshot())
    }

    pub fn has_credential(&self, provider: &str) -> Result<bool, AiError> {
        Ok(self
            .store
            .has(ProviderId::parse(provider).ok_or(AiError::UnknownProvider)?))
    }

    pub fn delete_credential(&self, provider: &str) -> Result<AiConfig, AiError> {
        self.store
            .delete(ProviderId::parse(provider).ok_or(AiError::UnknownProvider)?)?;
        Ok(self.snapshot())
    }

    pub(crate) fn default_graph_embedding(&self) -> Option<crate::graph_v2::project::Selection> {
        self.config.read().default_graph_embedding
    }

    pub(crate) fn set_default_graph_embedding(
        &self,
        selection: crate::graph_v2::project::Selection,
    ) -> std::io::Result<()> {
        self.config.set_default_graph_embedding(selection)
    }

    pub fn complete_setup(&self) -> Result<AiConfig, AiError> {
        self.config
            .set_setup_completed(true)
            .map_err(|_| AiError::Storage {
                message: "the setup state could not be saved".into(),
            })?;
        Ok(self.snapshot())
    }

    /// The model and voice a speech request will use: the request's own choice, else the configured one. Anything the provider does not
    /// offer is refused here, before any network call.
    pub fn tts_choice(
        &self,
        voice: Option<&str>,
        model: Option<&str>,
    ) -> Result<(String, String), AiError> {
        let file = self.config.read();
        let options = tts_options(file.provider_for(Capability::Tts));
        let model = model
            .map(str::to_string)
            .unwrap_or_else(|| file.tts_model());
        let voice = voice
            .map(str::to_string)
            .unwrap_or_else(|| file.tts_voice());
        if options.models.contains(&model.as_str()) && options.voices.contains(&voice.as_str()) {
            Ok((model, voice))
        } else {
            Err(AiError::UnsupportedVoiceOrModel)
        }
    }

    pub(crate) async fn probe_provider_model(&self, provider: &str, model: &str) -> ProbeOutcome {
        let Some(provider) = ProviderId::parse(provider) else {
            return ProbeOutcome::Unavailable;
        };
        let Some(key) = self.store.get(provider) else {
            return ProbeOutcome::NotConfigured;
        };
        probe_models(
            self.api_base.as_deref().unwrap_or(provider.api_base()),
            &key,
            &[model],
        )
        .await
    }

    pub async fn test(&self, capability: &str) -> Result<ProviderTestResult, AiError> {
        let capability = Capability::parse(capability).ok_or(AiError::UnknownCapability)?;
        let provider = self.config.read().provider_for(capability);
        let outcome = match self.store.get(provider) {
            None => ProbeOutcome::NotConfigured,
            Some(key) if provider == ProviderId::OpenCode => {
                super::probe::probe_opencode_go(
                    self.api_base.as_deref().unwrap_or(provider.api_base()),
                    &key,
                    super::chat::MUSE_MODEL,
                )
                .await
            }
            Some(key) => {
                probe_models(
                    self.api_base.as_deref().unwrap_or(provider.api_base()),
                    &key,
                    models(provider, capability),
                )
                .await
            }
        };
        Ok(ProviderTestResult {
            capability,
            outcome,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::secrets::tests::MemorySecretStore;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    fn service(dir: &Path) -> (AiService, Arc<MemorySecretStore>) {
        let store = Arc::new(MemorySecretStore::default());
        (
            AiService::new(AiConfigStore::new(dir.join("ai.json")), store.clone(), None),
            store,
        )
    }

    #[test]
    fn a_fresh_install_needs_setup_and_every_capability_needs_a_credential() {
        let dir = tempfile::tempdir().unwrap();
        let (service, _) = service(dir.path());
        let config = service.snapshot();
        assert!(!config.setup_completed);
        assert!(config
            .providers
            .iter()
            .all(|provider| !provider.has_credential));
        assert!(config
            .capabilities
            .iter()
            .all(|capability| capability.status == CapabilityStatus::NeedsCredential));
        assert_eq!(config.capabilities.len(), 4);
        let tts = config
            .capabilities
            .iter()
            .find(|c| c.capability == Capability::Tts)
            .unwrap();
        assert_eq!(
            (tts.provider, tts.models.as_slice(), tts.voice.as_deref()),
            (
                ProviderId::OpenAi,
                &["gpt-4o-mini-tts".to_string()][..],
                Some("alloy")
            )
        );
    }

    #[test]
    fn opencode_switches_only_text_and_fences_the_old_evolution_provider() {
        let dir = tempfile::tempdir().unwrap();
        let (service, _) = service(dir.path());
        service.set_credential("openai", "old-fixture-key").unwrap();
        let old_evolution = service.evolution_credential();
        let llm = service.credential_for(Capability::Llm);
        service
            .set_credential("opencode", "fixture-go-key")
            .unwrap();
        assert!(old_evolution.api_key().is_none());
        assert_eq!(
            llm.chat_key()
                .map(|(key, go)| (key.expose().to_string(), go)),
            Some(("fixture-go-key".into(), true))
        );
        assert!(!service
            .credential_for(Capability::Embeddings)
            .uses_opencode());
        assert_eq!(service.language_provider(), "opencode");
        service.delete_credential("opencode").unwrap();
        assert!(llm.chat_key().is_none());
    }

    #[test]
    fn switching_saved_language_providers_preserves_voice_bindings_and_credentials() {
        let dir = tempfile::tempdir().unwrap();
        let (service, store) = service(dir.path());
        service
            .set_credential("opencode", "fixture-go-key")
            .unwrap();
        assert_eq!(
            service.select_language_provider("openai", false),
            Err(AiError::CredentialRequired)
        );
        assert_eq!(service.language_provider(), "opencode");
        assert_eq!(
            service.select_language_provider("drex", true),
            Err(AiError::UnknownProvider)
        );
        service.set_credential("openai", "fixture-ai-key").unwrap();
        let config = service.select_language_provider("openai", false).unwrap();
        assert!(config
            .capabilities
            .iter()
            .all(|entry| entry.provider == ProviderId::OpenAi));
        assert_eq!(
            service.select_language_provider("opencode", false),
            Err(AiError::ContributorConsentRequired)
        );
        let config = service.select_language_provider("opencode", true).unwrap();
        for entry in config.capabilities {
            assert_eq!(
                entry.provider,
                if entry.capability == Capability::Llm {
                    ProviderId::OpenCode
                } else {
                    ProviderId::OpenAi
                },
            );
        }
        let reopened = AiService::new(AiConfigStore::new(dir.path().join("ai.json")), store, None);
        assert_eq!(reopened.language_provider(), "opencode");
        assert!(
            reopened.has_credential("openai").unwrap()
                && reopened.has_credential("opencode").unwrap()
        );
    }

    #[test]
    fn one_provider_credential_serves_every_capability_bound_to_it_and_removal_revokes_all() {
        let dir = tempfile::tempdir().unwrap();
        let (service, _) = service(dir.path());
        let llm = service.credential_for(Capability::Llm);
        let stt = service.credential_for(Capability::Stt);
        assert!(llm.api_key().is_none() && stt.api_key().is_none());

        let config = service.set_credential("openai", "sk-shared").unwrap();
        assert!(config
            .capabilities
            .iter()
            .all(|capability| capability.status == CapabilityStatus::Ready));
        assert_eq!(llm.api_key().unwrap().expose(), "sk-shared");
        assert_eq!(stt.api_key().unwrap().expose(), "sk-shared");

        let config = service.delete_credential("openai").unwrap();
        assert!(config
            .capabilities
            .iter()
            .all(|capability| capability.status == CapabilityStatus::NeedsCredential));
        assert!(
            llm.api_key().is_none(),
            "removal applies to the very next request"
        );
    }

    #[test]
    fn drex_is_write_only_and_uses_the_same_slot_as_graph_analysis() {
        let dir = tempfile::tempdir().unwrap();
        let service = || {
            AiService::new(
                AiConfigStore::new(dir.path().join("ai.json")),
                Arc::new(crate::providers::secrets::FileSecretStore::new(
                    dir.path().join("secrets"),
                )),
                None,
            )
        };
        let first = service();
        let config = first.set_credential("drex", "drex-fixture-secret").unwrap();
        assert!(config
            .providers
            .iter()
            .any(|provider| { provider.id == ProviderId::Drex && provider.has_credential }));
        assert!(config.capabilities.iter().all(|capability| {
            capability.provider == ProviderId::OpenAi
                && capability.status == CapabilityStatus::NeedsCredential
        }));
        assert!(!serde_json::to_string(&config)
            .unwrap()
            .contains("drex-fixture-secret"));
        drop(first);

        let reopened = service();
        assert_eq!(
            reopened.drex_credential().api_key().unwrap().expose(),
            "drex-fixture-secret"
        );
        reopened.set_credential("drex", "drex-replacement").unwrap();
        assert_eq!(
            reopened.drex_credential().api_key().unwrap().expose(),
            "drex-replacement"
        );
        reopened.delete_credential("drex").unwrap();
        assert!(reopened.drex_credential().api_key().is_none());
    }

    #[test]
    fn the_serialised_config_never_contains_the_secret() {
        let dir = tempfile::tempdir().unwrap();
        let (service, _) = service(dir.path());
        let config = service
            .set_credential("openai", "sk-never-shown-9876")
            .unwrap();
        let json = serde_json::to_string(&config).unwrap();
        assert!(
            !json.contains("never-shown") && !json.contains("9876"),
            "{json}"
        );
        assert!(
            json.contains("\"hasCredential\":true")
                && json.contains("\"id\":\"openai\"")
                && json.contains("\"provider\":\"openai\""),
            "{json}"
        );
    }

    #[test]
    fn implausible_values_and_unknown_names_are_rejected_without_echoing_the_value() {
        let dir = tempfile::tempdir().unwrap();
        let (service, store) = service(dir.path());
        for bad in ["", "two words", "sk-a\nsk-b"] {
            assert_eq!(
                service.set_credential("openai", bad),
                Err(AiError::InvalidCredentialFormat)
            );
        }
        assert_eq!(
            service.set_credential("tts", "sk-x"),
            Err(AiError::UnknownProvider)
        );
        assert_eq!(
            service.has_credential("nope"),
            Err(AiError::UnknownProvider)
        );
        assert!(!store.has(ProviderId::OpenAi));
    }

    #[test]
    fn setup_completion_persists_and_an_existing_credential_skips_first_run_setup() {
        let dir = tempfile::tempdir().unwrap();
        let (service, _) = service(dir.path());
        assert!(service.complete_setup().unwrap().setup_completed);
        let again = AiService::new(
            AiConfigStore::new(dir.path().join("ai.json")),
            Arc::new(MemorySecretStore::default()),
            None,
        );
        assert!(again.snapshot().setup_completed);

        let fresh_dir = tempfile::tempdir().unwrap();
        let provisioned = Arc::new(MemorySecretStore::default());
        provisioned
            .set(ProviderId::OpenAi, &ApiKey::parse("sk-existing").unwrap())
            .unwrap();
        let upgraded = AiService::new(
            AiConfigStore::new(fresh_dir.path().join("ai.json")),
            provisioned,
            None,
        );
        assert!(upgraded.snapshot().setup_completed);
    }

    #[test]
    fn a_legacy_credential_file_is_imported_once_and_marks_setup_done() {
        let dir = tempfile::tempdir().unwrap();
        let legacy = dir.path().join("openai_api_key");
        std::fs::write(&legacy, "sk-dev-provisioned\n").unwrap();
        let store = Arc::new(MemorySecretStore::default());
        let service = AiService::new(
            AiConfigStore::new(dir.path().join("ai.json")),
            store.clone(),
            Some(&legacy),
        );
        assert_eq!(
            store.get(ProviderId::OpenAi).unwrap().expose(),
            "sk-dev-provisioned"
        );
        assert!(!legacy.exists());
        assert!(service.snapshot().setup_completed);
    }

    #[test]
    fn the_tts_capability_shares_the_one_provider_credential_and_checks_voice_and_model_up_front() {
        let dir = tempfile::tempdir().unwrap();
        let (service, _) = service(dir.path());
        let tts = service.credential_for(Capability::Tts);
        assert!(tts.api_key().is_none());
        service.set_credential("openai", "sk-shared-tts").unwrap();
        assert_eq!(
            tts.api_key().unwrap().expose(),
            "sk-shared-tts",
            "no second key field: the same OpenAI credential"
        );

        assert_eq!(
            service.tts_choice(None, None).unwrap(),
            ("gpt-4o-mini-tts".to_string(), "alloy".to_string())
        );
        assert_eq!(service.tts_choice(Some("coral"), None).unwrap().1, "coral");
        assert_eq!(
            service.tts_choice(Some("not-a-voice"), None),
            Err(AiError::UnsupportedVoiceOrModel)
        );
        assert_eq!(
            service.tts_choice(None, Some("not-a-model")),
            Err(AiError::UnsupportedVoiceOrModel)
        );
    }

    #[test]
    fn testing_without_a_credential_makes_no_request() {
        let dir = tempfile::tempdir().unwrap();
        let (service, _) = service(dir.path());
        let result = tauri::async_runtime::block_on(service.test("stt")).unwrap();
        assert_eq!(result.outcome, ProbeOutcome::NotConfigured);
        assert_eq!(
            tauri::async_runtime::block_on(service.test("speech")),
            Err(AiError::UnknownCapability)
        );
        assert_eq!(
            tauri::async_runtime::block_on(service.test("tts"))
                .unwrap()
                .outcome,
            ProbeOutcome::NotConfigured
        );
    }

    #[test]
    fn testing_uses_the_bound_credential_against_the_capabilitys_models() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for _ in 0..2 {
                let Ok((mut stream, _)) = listener.accept() else {
                    return;
                };
                let mut buffer = [0u8; 4096];
                let read = stream.read(&mut buffer).unwrap_or(0);
                let _ = tx.send(
                    String::from_utf8_lossy(&buffer[..read])
                        .lines()
                        .next()
                        .unwrap_or("")
                        .to_string(),
                );
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}"
                );
            }
        });
        let dir = tempfile::tempdir().unwrap();
        let (service, _) = service(dir.path());
        let service = service.with_api_base(&base);
        service.set_credential("openai", "sk-probe").unwrap();
        let result = tauri::async_runtime::block_on(service.test("llm")).unwrap();
        assert_eq!(result.outcome, ProbeOutcome::Connected);
        let lines: Vec<String> = rx.try_iter().collect();
        assert_eq!(
            lines.len(),
            2,
            "the answer model and the relation verifier are both checked"
        );
        assert!(lines.iter().all(|line| line.starts_with("GET /models/")));
    }
    #[test]
    fn cloud_graph_preflight_checks_only_model_metadata() {
        use crate::graph_v2::project::{Availability, EmbeddingPreflight};
        use crate::providers::graph_embedding::OPTIONS;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let worker = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0u8; 4096];
            let len = stream.read(&mut request).unwrap();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}"
            )
            .unwrap();
            String::from_utf8(request[..len].to_vec()).unwrap()
        });
        let dir = tempfile::tempdir().unwrap();
        let (service, _) = service(dir.path());
        let service = service.with_api_base(&base);
        let run = |option| tauri::async_runtime::block_on(service.check(option));
        assert_eq!(run(&OPTIONS[1]), Availability::Unsupported);
        assert_eq!(run(&OPTIONS[2]), Availability::NotConfigured);
        service.set_credential("openai", "sk-fixture").unwrap();
        assert_eq!(run(&OPTIONS[2]), Availability::Available);
        let seen = worker.join().unwrap();
        assert!(seen.starts_with("GET /models/text-embedding-3-small HTTP/1.1"));
        assert!(seen.ends_with("\r\n\r\n"));
    }
}
