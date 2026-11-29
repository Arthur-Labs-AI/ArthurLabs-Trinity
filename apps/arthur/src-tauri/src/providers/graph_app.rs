//! Frozen Luna operations for user-initiated diagnostic graph processing.
use crate::async_util::BoxFuture;
use crate::graph_v2::{
    app_usage::{self, StepUsage},
    claims::{ClaimExtractor, Extraction, ExtractionFailure, Snapshot},
    classification::{self, Completion, Descriptor, Failure, Provider, ProviderFailure},
    ontology::Label,
    project::ExecutionMode,
    verification::{self, Verifier},
};
use serde_json::{json, Value};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, OnceLock,
    },
    time::Duration,
};

use super::{
    ai::AiService,
    credentials::CredentialSource,
    graph_drex::Drex,
    graph_extraction_wire::{extraction, extraction_schema, EXTRACT_INSTRUCTIONS},
    graph_luna_wire::{self, decode_completion, request_pair, validate_count},
    graph_semantic::{structured_body, LUNA_MODEL, LUNA_STANDARD_INPUT, LUNA_STANDARD_OUTPUT},
    graph_verifier_wire as wire,
};

const GENERAL_LIMIT: usize = graph_luna_wire::INPUT_CAP as usize;
#[cfg(not(feature = "cg2-ui-fixture"))]
const ENDPOINT: &str = "https://api.openai.com/v1/responses";
#[cfg(feature = "cg2-ui-fixture")]
const ENDPOINT: &str = "http://127.0.0.1:15492/v1/responses";
#[cfg(not(feature = "cg2-ui-fixture"))]
const MUSE_ENDPOINT: &str = "https://opencode.ai/inference/go/openai/v1/responses";
#[cfg(feature = "cg2-ui-fixture")]
const MUSE_ENDPOINT: &str = "http://127.0.0.1:15492/v1/responses";
const P4_LIMIT: usize = 12_288;
const P4_OUTPUT: u32 = 2048;
const MUSE_OUTPUT_LIMIT: u32 = 131_072;
pub(crate) const LEGACY_LUNA_EXTRACTOR: &str = "cg2.extraction.unique-quotes.luna.1";
pub(crate) const PREVIOUS_LUNA_EXTRACTOR: &str = "cg2.extraction.unique-quotes.luna.2";
pub(crate) const LUNA_EXTRACTOR: &str = "cg2.extraction.source-preserving.luna.4";
pub(crate) const LEGACY_LUNA_VERIFIER: &str = "cg2.verification.scr.luna-diagnostic.1";
pub(crate) const PREVIOUS_MUSE_VERIFIER: &str = "cg2.verification.scr.muse-diagnostic.3";
pub(crate) const MUSE_VERIFIER: &str = "cg2.verification.scr.muse-diagnostic.4";
pub(crate) const LUNA_VERIFIER: &str = "cg2.verification.scr.luna-diagnostic.4";
const APP_CITATION_INSTRUCTIONS: &str = "Each condition, quantifier, scope and time quote must lie entirely inside one anchor or context quote of that same claim. Prefer a complete sentence anchor that includes its qualifiers; do not anchor only the main clause and leave its condition outside. Anchors within one claim must not overlap. Use context_group=null when context is empty. All quoted text must be exact and unique within its source field; expand a repeated fragment to an unambiguous sentence.";
const SOURCE_PRESERVING_INSTRUCTIONS: &str = "Do not turn temporal sequence (after, before, during), test circumstances, or concessive even when into only_when. Use only_when solely for a necessary condition of the selected governed action. If testing is required before publication, do not assert testing happens only when publishing; preserve the requirement and governed publication in the statement/context. Keep timing in time/context and concessive clauses in context when none of the condition enums fits. Select every independent body proposition, including parallel accounting obligations; do not hide one solely inside another claim's anchor. Resolve pronouns using exact antecedent context from the same source. Preserve rationale as rationale: which supports X does not assert that X exists and must not become an uncertain existence hypothesis. A title is context, not an additional claim when it restates or weakens the body. Do not create title questions or title-only pseudo-claims. Keep the projected predicate and object limited to the selected assertion. Predicate words must occur verbatim in that selected assertion, rather than being inferred from a title or context. Split compound action clauses into distinct propositions; surrounding actions remain context, not evidence that this selected claim asserts them. Scope sentences, historical effects and explanatory rationale must never inherit the main action or become a governing rule. Bind pronoun antecedents with exact context, without replacing the selected predicate. Preserve the same modality, qualifiers and negation as the original assertion. If all distinct assertions cannot fit faithfully, return partial.";
fn validate_body_assertions(result: &Extraction) -> Result<(), Failure> {
    if result.claims.iter().any(|c| {
        c.anchors
            .iter()
            .all(|a| a.field == crate::graph_v2::claims::Field::Title)
    }) {
        return Err(Failure::InvalidAssessment);
    }
    Ok(())
}
fn extraction_body(descriptor: &Descriptor, snapshot: &Snapshot) -> Value {
    let instructions = if descriptor.capability_version == LUNA_EXTRACTOR
        || descriptor.capability_version == MUSE_EXTRACTOR
    {
        format!(
            "{EXTRACT_INSTRUCTIONS} {APP_CITATION_INSTRUCTIONS} {SOURCE_PRESERVING_INSTRUCTIONS}"
        )
    } else {
        EXTRACT_INSTRUCTIONS.to_owned()
    };
    structured_body(
        descriptor,
        &instructions,
        &json!({"title":snapshot.title,"body":snapshot.body}).to_string(),
        "cg2_extraction",
        extraction_schema(),
    )
}
pub(crate) const CAPPED_MUSE_EXTRACTOR: &str = "cg2.extraction.unique-quotes.luna.1.muse";
pub(crate) const PREVIOUS_MUSE_EXTRACTOR: &str = "cg2.extraction.unique-quotes.muse.3";
pub(crate) const MUSE_EXTRACTOR: &str = "cg2.extraction.source-preserving.muse.5";

fn descriptor(version: &str, reasoning: bool, input: usize, output: u32) -> Descriptor {
    Descriptor {
        provider: "openai".into(),
        model: LUNA_MODEL.into(),
        revision: Some(LUNA_MODEL.into()),
        mode: ExecutionMode::Cloud,
        capability_version: version.into(),
        reasoning,
        structured: true,
        max_batch: 1,
        max_input_bytes: input,
        max_output_tokens: output,
        input_microusd_per_million: LUNA_STANDARD_INPUT,
        output_microusd_per_million: LUNA_STANDARD_OUTPUT,
    }
}

pub(crate) fn exact_muse(desc: &Descriptor) -> bool {
    desc.provider == "opencode"
        && desc.mode == ExecutionMode::Cloud
        && desc.model == super::chat::MUSE_MODEL
        && desc.revision.as_deref() == Some(super::chat::MUSE_MODEL)
}

pub(crate) fn system_two_descriptor() -> Descriptor {
    descriptor("cg2.semantic.scr.luna.1", true, GENERAL_LIMIT, 4096)
}

fn fits_wire(chat: &Value, cap: usize) -> bool {
    chat.to_string().len().saturating_add(4096) <= cap
}

pub(crate) fn system_two_body(
    descriptor: &Descriptor,
    request: &classification::Request,
) -> Result<Value, Failure> {
    let body = super::graph_semantic::body(descriptor, request)?;
    if !fits_wire(&body, descriptor.max_input_bytes) {
        return Err(Failure::Budget);
    }
    Ok(body)
}

pub(crate) struct Providers {
    pub(crate) one: Drex,
    pub(crate) two: SystemTwo,
    pub(crate) extractor: Extractor,
    pub(crate) verifier: DiagnosticVerifier,
    /// CGv2.5 Phase 1c unified evidence reasoner (used only with the
    /// `cg25.reasoner` owner flag).
    pub(crate) reasoner: Arc<AppReasoner>,
    /// Contract v2 adapter (semantic remediation); selected by owner flag.
    pub(crate) reasoner_v2: Arc<AppReasoner>,
    pub(crate) overrun: Arc<AtomicBool>,
    pub(crate) throttle: Arc<OnceLock<Failure>>,
}

impl Providers {
    pub(crate) fn with_audit(
        mut self,
        root: &std::path::Path,
        project: &str,
    ) -> Result<Self, &'static str> {
        if !project
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        {
            return Err("graph_diagnostic_config_invalid");
        }
        let path = root.join(format!("graph-generation-{project}.jsonl"));
        for luna in [&mut self.extractor.0, &mut self.two.0, &mut self.verifier.0] {
            luna.audit = Some(path.clone());
        }
        if let Some(reasoner) = Arc::get_mut(&mut self.reasoner) {
            reasoner.0.audit = Some(path.clone());
        }
        if let Some(reasoner) = Arc::get_mut(&mut self.reasoner_v2) {
            reasoner.0.audit = Some(path.clone());
        }
        Ok(self)
    }

    pub(crate) fn new(
        ai: &AiService,
        usage: &Arc<StepUsage>,
        provider: &str,
    ) -> Result<Self, Failure> {
        let muse = provider == "opencode";
        let credential = ai
            .named_graph_credential(provider)
            .ok_or(Failure::NotConfigured)?;
        let s2 = system_two_descriptor();
        let mut p1 = descriptor(LUNA_EXTRACTOR, false, GENERAL_LIMIT, 2048);
        let p4 = descriptor(LUNA_VERIFIER, false, P4_LIMIT * 2, P4_OUTPUT * 2);
        let adapt = |mut desc: Descriptor| {
            if muse {
                desc.provider = provider.into();
                desc.model = super::chat::MUSE_MODEL.into();
                desc.revision = Some(desc.model.clone());
                desc.capability_version = if desc.capability_version.contains("verification") {
                    MUSE_VERIFIER.into()
                } else {
                    "cg2.semantic.scr.muse.1".into()
                };
                desc.output_microusd_per_million = 200_000;
            }
            desc
        };
        p1 = adapt(p1);
        if muse {
            p1.capability_version = MUSE_EXTRACTOR.into();
            p1.max_output_tokens = MUSE_OUTPUT_LIMIT;
        }
        let session = uuid::Uuid::new_v4().to_string();
        let drex = Drex::new(ai.drex_credential())?;
        #[cfg(all(unix, feature = "cg2-ui-fixture"))]
        let drex = drex.loopback("http://127.0.0.1:15492/v1/systemone");
        let overrun = Arc::new(AtomicBool::new(false));
        let throttle = Arc::new(OnceLock::new());
        Ok(Self {
            one: drex,
            two: SystemTwo(Luna::new(
                adapt(s2),
                credential.clone(),
                session.clone(),
                overrun.clone(),
                throttle.clone(),
                usage.clone(),
            )?),
            extractor: Extractor(Luna::new(
                p1,
                credential.clone(),
                session.clone(),
                overrun.clone(),
                throttle.clone(),
                usage.clone(),
            )?),
            reasoner: Arc::new(AppReasoner(
                Luna::new(
                    reasoner_descriptor(muse, provider, crate::graph_v2::reasoner::Contract::V1),
                    credential.clone(),
                    session.clone(),
                    overrun.clone(),
                    throttle.clone(),
                    usage.clone(),
                )?,
                crate::graph_v2::reasoner::Contract::V1,
            )),
            reasoner_v2: Arc::new(AppReasoner(
                Luna::new(
                    reasoner_descriptor(muse, provider, crate::graph_v2::reasoner::Contract::V2),
                    credential.clone(),
                    session.clone(),
                    overrun.clone(),
                    throttle.clone(),
                    usage.clone(),
                )?,
                crate::graph_v2::reasoner::Contract::V2,
            )),
            verifier: DiagnosticVerifier(Luna::new(
                adapt(p4),
                credential,
                session,
                overrun.clone(),
                throttle.clone(),
                usage.clone(),
            )?),
            overrun,
            throttle,
        })
    }
}

fn failure(reason: Failure, reply: Option<&Completion>) -> ProviderFailure {
    ProviderFailure {
        reason,
        input_tokens: reply.and_then(|r| r.input_tokens),
        output_tokens: reply.and_then(|r| r.output_tokens),
    }
}

fn throttle_reason(bytes: &[u8]) -> Failure {
    let Ok(payload) = serde_json::from_slice::<Value>(bytes) else {
        return Failure::ProviderThrottled;
    };
    for key in ["code", "type"] {
        match payload["error"][key].as_str() {
            Some(
                "insufficient_quota"
                | "credit_balance_exhausted"
                | "organization_usage_limit_exceeded"
                | "organization_spend_limit_exceeded"
                | "project_spend_limit_exceeded",
            ) => {
                return Failure::ProviderQuota;
            }
            Some("rate_limit_exceeded") => return Failure::ProviderRateLimit,
            _ => {}
        }
    }
    Failure::ProviderThrottled
}

async fn read_throttle_reason(response: &mut reqwest::Response) -> Failure {
    let mut bytes = Vec::new();
    loop {
        match response.chunk().await {
            Ok(None) => return throttle_reason(&bytes),
            Ok(Some(chunk)) if bytes.len().saturating_add(chunk.len()) <= 8192 => {
                bytes.extend_from_slice(&chunk);
            }
            _ => return Failure::ProviderThrottled,
        }
    }
}

#[cfg(test)]
#[test]
fn graph_v2_luna_distinguishes_throttling_from_local_budget() {
    assert_eq!(
        throttle_reason(br#"{"error":{"code":"rate_limit_exceeded"}}"#),
        Failure::ProviderRateLimit
    );
    assert_eq!(
        throttle_reason(br#"{"error":{"code":"project_spend_limit_exceeded"}}"#),
        Failure::ProviderQuota
    );
    assert_eq!(
        throttle_reason(br#"{"error":{"type":"insufficient_quota","code":null}}"#),
        Failure::ProviderQuota
    );
    assert_eq!(
        throttle_reason(b"Too Many Requests"),
        Failure::ProviderThrottled
    );
}

struct Luna {
    descriptor: Descriptor,
    credential: Arc<dyn CredentialSource>,
    http: reqwest::Client,
    session: String,
    overrun: Arc<AtomicBool>,
    throttle: Arc<OnceLock<Failure>>,
    usage: Arc<StepUsage>,
    audit: Option<std::path::PathBuf>,
}

impl Luna {
    fn new(
        descriptor: Descriptor,
        credential: Arc<dyn CredentialSource>,
        session: String,
        overrun: Arc<AtomicBool>,
        throttle: Arc<OnceLock<Failure>>,
        usage: Arc<StepUsage>,
    ) -> Result<Self, Failure> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(45))
            .connect_timeout(Duration::from_secs(12))
            .retry(reqwest::retry::never())
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| Failure::Unavailable)?;
        Ok(Self {
            descriptor,
            credential,
            http,
            session,
            overrun,
            throttle,
            usage,
            audit: None,
        })
    }

    fn descriptor(&self) -> &Descriptor {
        &self.descriptor
    }

    fn audit(&self, attempt: &str, event: Value) -> Result<(), ProviderFailure> {
        use std::io::Write;
        let Some(path) = &self.audit else {
            return Ok(());
        };
        let mut options = std::fs::OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let record = json!({"at":time::OffsetDateTime::now_utc().to_string(),
            "request_id":attempt,"provider":self.descriptor.provider,"model":self.descriptor.model,
            "operation":self.descriptor.capability_version,"event":event});
        let mut bytes =
            serde_json::to_vec(&record).map_err(|_| failure(Failure::Unavailable, None))?;
        bytes.push(b'\n');
        options
            .open(path)
            .and_then(|mut f| {
                f.write_all(&bytes)?;
                f.sync_data()
            })
            .map_err(|_| failure(Failure::Unavailable, None))
    }

    fn validation_audit(
        &self,
        request: &verification::Request,
        stage: &str,
        bytes: &[u8],
        reason: Failure,
    ) {
        // Selector positions and response identity only; no arbitrary response
        // prose, source quotes, headers or credentials in diagnostic events.
        let value: Value = serde_json::from_slice(bytes).unwrap_or(Value::Null);
        let slots = wire::selector_diagnostics(&value, request);
        let _=self.audit(&request.attempt,json!({"state":"validation_failure","stage":stage,
            "candidate_id":request.observation.input.pair.id,"failure":reason,
            "response_bytes":bytes.len(),"response_sha256":crate::graph_v2::embedding::digest(bytes),
            "selectors":slots,"a_assertions":request.observation.input.a.claim.anchors.len(),
            "b_assertions":request.observation.input.b.claim.anchors.len()}));
    }

    async fn post(
        &self,
        endpoint: &str,
        attempt: &str,
        body: &Value,
    ) -> Result<Value, ProviderFailure> {
        let key = self
            .credential
            .api_key()
            .ok_or_else(|| failure(Failure::NotConfigured, None))?;
        let mut outgoing = self
            .http
            .post(endpoint)
            .bearer_auth(key.expose())
            .header("Idempotency-Key", attempt);
        if exact_muse(self.descriptor()) {
            outgoing = outgoing
                .header("User-Agent", "ArthurStudio/0.1")
                .header("x-opencode-session", &self.session);
        }
        self.audit(attempt, json!({"state":"dispatch","endpoint":endpoint}))?;
        let mut response = outgoing.json(body).send().await.map_err(|err| {
            failure(
                if err.is_timeout() {
                    Failure::Timeout
                } else {
                    Failure::UnknownAttempt
                },
                None,
            )
        })?;
        if !response.status().is_success() {
            let status = response.status().as_u16();
            self.audit(attempt, json!({"state":"http_error","http_status":status}))?;
            let reason = match response.status().as_u16() {
                400 if exact_muse(self.descriptor()) => {
                    let mut bytes = Vec::new();
                    while let Ok(Some(chunk)) = response.chunk().await {
                        if bytes.len() + chunk.len() > 8192 {
                            break;
                        }
                        bytes.extend_from_slice(&chunk);
                    }
                    if let Ok(e) = serde_json::from_slice::<Value>(&bytes) {
                        self.audit(attempt, json!({"state":"request_rejected","http_status":status,
                            "error_type":e.pointer("/error/type"),"error_code":e.pointer("/error/code"),
                            "error_param":e.pointer("/error/param")}))?;
                    }
                    let _ = self.throttle.set(Failure::InvalidSchema);
                    Failure::InvalidSchema
                }
                404 if exact_muse(self.descriptor()) => {
                    let _ = self.throttle.set(Failure::InvalidSchema);
                    Failure::InvalidSchema
                }
                401 | 403 => {
                    let _ = self.throttle.set(Failure::NotConfigured);
                    Failure::NotConfigured
                }
                408 | 504 => Failure::Timeout,
                429 => {
                    // Read only a small error envelope and retain only an allowlisted category.
                    let reason = read_throttle_reason(&mut response).await;
                    let _ = self.throttle.set(reason);
                    reason
                }
                _ => Failure::Unavailable,
            };
            return Err(failure(reason, None));
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|_| failure(Failure::UnknownAttempt, None))?
        {
            if bytes.len().saturating_add(chunk.len()) > 4 * 1024 * 1024 {
                return Err(failure(Failure::InvalidSchema, None));
            }
            bytes.extend(chunk);
        }
        let parsed: Value = serde_json::from_slice(&bytes)
            .map_err(|err| failure(classification::decode_wire_error(&err), None))?;
        self.audit(
            attempt,
            json!({"state":"response","http_status":200,
            "response_model":parsed.get("model"),"response_status":parsed.get("status"),
            "usage":parsed.get("usage"),"allowance":parsed.pointer("/opencode/allowance")}),
        )?;
        Ok(parsed)
    }

    async fn bounded(
        &self,
        descriptor: &Descriptor,
        chat: &Value,
        attempt: &str,
        cap: usize,
    ) -> Result<Completion, ProviderFailure> {
        if let Some(&reason) = self.throttle.get() {
            return Err(failure(reason, None));
        }
        if self.overrun.load(Ordering::Acquire) {
            return Err(failure(Failure::Budget, None));
        }
        if !fits_wire(chat, descriptor.max_input_bytes) {
            return Err(failure(Failure::Budget, None));
        }
        let input_rate = descriptor.input_microusd_per_million;
        let output_rate = descriptor.output_microusd_per_million;
        let dispatch = self
            .usage
            .dispatch(app_usage::cost(
                cap as u64,
                descriptor.max_output_tokens.into(),
                input_rate,
                output_rate,
            ))
            .ok_or_else(|| failure(Failure::Budget, None))?;
        let (count, generation) = request_pair(chat, descriptor);
        let muse = exact_muse(descriptor);
        let response = if muse {
            let mut generation = generation;
            let object = generation
                .as_object_mut()
                .expect("responses request is an object");
            for field in ["truncation", "service_tier", "temperature"] {
                object.remove(field);
            }
            generation["reasoning"] = json!({"effort":"minimal"});
            self.post(MUSE_ENDPOINT, attempt, &generation).await?
        } else {
            let count_result = self
                .post(
                    &format!("{ENDPOINT}/input_tokens"),
                    &format!("{attempt}-count"),
                    &count,
                )
                .await
                .and_then(|reply| validate_count(&reply).map_err(|reason| failure(reason, None)));
            match count_result {
                Ok(input) if input <= cap as u64 => {}
                result => {
                    dispatch.report(0);
                    return Err(result
                        .err()
                        .unwrap_or_else(|| failure(Failure::Budget, None)));
                }
            }
            self.post(ENDPOINT, attempt, &generation).await?
        };
        let reply = decode_completion(&response, descriptor);
        let (input, output) = match &reply {
            Ok(reply) => (reply.input_tokens, reply.output_tokens),
            Err(error) if muse && matches!(error.reason, Failure::Truncated | Failure::Refused) => {
                (error.input_tokens, error.output_tokens)
            }
            Err(_) => return reply,
        };
        if (!muse && response["service_tier"] != "default")
            || response
                .pointer("/usage/input_tokens_details/cache_write_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0)
                != 0
            || input.is_some_and(|n| n > cap as u64)
            || output.is_some_and(|n| n > u64::from(descriptor.max_output_tokens))
            || (reply.is_ok() && input.zip(output).is_none())
        {
            self.overrun.store(true, Ordering::Release);
            return Err(ProviderFailure {
                reason: Failure::CostOverrun,
                input_tokens: input,
                output_tokens: output,
            });
        }
        if let Some((input, output)) = input.zip(output) {
            dispatch.report(app_usage::cost(input, output, input_rate, output_rate));
        }
        reply
    }
}

pub(crate) const LUNA_REASONER: &str = "cg25.reasoner.luna.1";
pub(crate) const MUSE_REASONER: &str = "cg25.reasoner.muse.1";
pub(crate) const LUNA_REASONER_V2: &str = "cg25.reasoner.luna.2.prerequisite.6";
pub(crate) const LUNA_REASONER_V2_EFFORT: &str = "low";
pub(crate) const MUSE_REASONER_V2: &str = "cg25.reasoner.muse.2.4";
/// V2 reasoner versions superseded by a changed predicate or procedure
/// (ontology 2.0.2 widened `extends`; .3/.2.2 add the swapped second look and
/// rule-versus-case contradictions; luna .4 the contradiction test; luna .5-.6/muse .2.3-.2.4 accept a
/// present description contradicting a rule). Pairs they resolved, or that failed
/// validation under them, are judged again once.
pub(crate) const RETIRED_REASONERS_V2: [&str; 10] = [
    "cg25.reasoner.luna.2",
    "cg25.reasoner.luna.2.prerequisite.1",
    "cg25.reasoner.luna.2.prerequisite.2",
    "cg25.reasoner.luna.2.prerequisite.3",
    "cg25.reasoner.luna.2.prerequisite.4",
    "cg25.reasoner.luna.2.prerequisite.5",
    "cg25.reasoner.muse.2",
    "cg25.reasoner.muse.2.1",
    "cg25.reasoner.muse.2.2",
    "cg25.reasoner.muse.2.3",
];
const REASONER_OUTPUT: u32 = 6144;

fn reasoner_descriptor(
    muse: bool,
    provider: &str,
    contract: crate::graph_v2::reasoner::Contract,
) -> Descriptor {
    let v2 = contract == crate::graph_v2::reasoner::Contract::V2;
    let mut d = descriptor(
        if v2 { LUNA_REASONER_V2 } else { LUNA_REASONER },
        false,
        GENERAL_LIMIT,
        REASONER_OUTPUT,
    );
    if muse {
        d.provider = provider.into();
        d.model = super::chat::MUSE_MODEL.into();
        d.revision = Some(d.model.clone());
        d.capability_version = if v2 { MUSE_REASONER_V2 } else { MUSE_REASONER }.into();
        d.output_microusd_per_million = 200_000;
    }
    d
}

/// The unified reasoner: one structured request per focus batch. The
/// instructions and strict schema come from `graph_v2::reasoner`; ontology
/// definitions are appended exactly as for S2.
pub(crate) struct AppReasoner(Luna, crate::graph_v2::reasoner::Contract);
#[cfg(test)]
impl AppReasoner {
    pub(crate) fn luna_v2_for_qualification(
        ai: &AiService,
        usage: Arc<StepUsage>,
        baseline: bool,
    ) -> Result<Self, Failure> {
        use crate::graph_v2::reasoner::Contract;
        let credential = ai
            .named_graph_credential("openai")
            .ok_or(Failure::NotConfigured)?;
        let mut descriptor = reasoner_descriptor(false, "openai", Contract::V2);
        if baseline {
            descriptor.capability_version = "cg25.reasoner.luna.2".into();
        }
        Ok(Self(
            Luna::new(
                descriptor,
                credential,
                uuid::Uuid::new_v4().to_string(),
                Arc::new(AtomicBool::new(false)),
                Arc::new(OnceLock::new()),
                usage,
            )?,
            Contract::V2,
        ))
    }
}

impl crate::graph_v2::reasoner::Reasoner for AppReasoner {
    fn descriptor(&self) -> &Descriptor {
        self.0.descriptor()
    }
    fn contract(&self) -> crate::graph_v2::reasoner::Contract {
        self.1
    }
    fn reason<'a>(
        &'a self,
        request: &'a crate::graph_v2::reasoner::Request,
    ) -> BoxFuture<'a, Result<Completion, ProviderFailure>> {
        Box::pin(async move {
            use crate::graph_v2::reasoner as r;
            let mut completion = self.once(request).await?;
            if self.1 != r::Contract::V2 {
                return Ok(completion);
            }
            // Second look: whether a link is seen depends on which idea is the
            // focus (labelled eval: 22 of 39 links were found from both sides,
            // 33 from at least one). Ask once more, swapped, for each partner
            // judged unrelated. Best effort: a failed second look keeps the
            // first answer.
            let Ok(mut output) = r::decode(&completion.bytes) else {
                return Ok(completion);
            };
            let mut changed = false;
            for index in r::unrelated_partners(request, &output) {
                let Ok(second) = self.once(&r::swapped_request(request, index)).await else {
                    continue;
                };
                add_usage(&mut completion, &second);
                if let Ok(swapped) = r::decode(&second.bytes) {
                    r::merge_swapped(&mut output, index, swapped);
                    changed = true;
                }
            }
            if changed {
                completion.bytes =
                    serde_json::to_vec(&output).map_err(|_| failure(Failure::Malformed, None))?;
            }
            Ok(completion)
        })
    }
}

fn add_usage(total: &mut Completion, more: &Completion) {
    let sum = |a: Option<u64>, b: Option<u64>| a.zip(b).map(|(a, b)| a + b);
    total.input_tokens = sum(total.input_tokens, more.input_tokens);
    total.output_tokens = sum(total.output_tokens, more.output_tokens);
}

impl AppReasoner {
    /// One reasoner request, exactly as dispatched to the provider.
    async fn once(
        &self,
        request: &crate::graph_v2::reasoner::Request,
    ) -> Result<Completion, ProviderFailure> {
        {
            use crate::graph_v2::reasoner::{self as r, Reasoner as _};
            request
                .validate()
                .map_err(|_| failure(Failure::Budget, None))?;
            let mut instructions = if self.descriptor().capability_version == LUNA_REASONER_V2 {
                r::luna_v2_system_prompt()
            } else {
                r::system_prompt(self.1)
            };
            if request
                .partners
                .iter()
                .any(|p| !p.retry_feedback.is_empty())
            {
                instructions.push('\n');
                instructions.push_str(r::RETRY_INSTRUCTIONS);
            }
            let mut body = super::graph_semantic::structured_body(
                self.descriptor(),
                &instructions,
                &r::wire_input(request).to_string(),
                "cg25_reasoner",
                self.1.schema(),
            );
            if self.descriptor().capability_version == LUNA_REASONER_V2 {
                // Measured on the Coffee shop pairs: with no reasoning Luna
                // abstains on real extensions; low reasoning finds them
                // consistently without adding false relations.
                body["reasoning_effort"] = json!(LUNA_REASONER_V2_EFFORT);
            }
            self.0
                .bounded(self.descriptor(), &body, &request.id, GENERAL_LIMIT)
                .await
        }
    }
}

pub(crate) struct SystemTwo(Luna);
impl Provider for SystemTwo {
    fn descriptor(&self) -> &Descriptor {
        self.0.descriptor()
    }

    fn classify<'a>(
        &'a self,
        request: &'a classification::Request,
    ) -> BoxFuture<'a, Result<Completion, ProviderFailure>> {
        Box::pin(async move {
            if request.stage != classification::Stage::Two || request.inputs.len() != 1 {
                return Err(failure(Failure::Unsupported, None));
            }
            let body = system_two_body(self.descriptor(), request)
                .map_err(|reason| failure(reason, None))?;
            let response = self
                .0
                .bounded(self.descriptor(), &body, &request.id, GENERAL_LIMIT)
                .await?;
            super::graph_semantic::normalize_scr(response, request)
        })
    }
}

pub(crate) struct Extractor(Luna);
impl ClaimExtractor for Extractor {
    fn version(&self) -> &str {
        &self.0.descriptor().capability_version
    }
    fn accepts_complete_projection(&self, version: &str) -> bool {
        version == self.version()
            || (self.version() == LUNA_EXTRACTOR
                && matches!(
                    version,
                    LEGACY_LUNA_EXTRACTOR
                        | PREVIOUS_LUNA_EXTRACTOR
                        | "cg2.extraction.source-preserving.luna.3"
                ))
            || (self.version() == MUSE_EXTRACTOR
                && matches!(
                    version,
                    PREVIOUS_MUSE_EXTRACTOR | "cg2.extraction.source-preserving.muse.4"
                ))
    }
    fn extract<'a>(
        &'a self,
        snapshot: &'a Snapshot,
    ) -> BoxFuture<'a, Result<Extraction, ExtractionFailure>> {
        Box::pin(async move {
            let attempt = classification::fingerprint(&(self.version(), &snapshot.key));
            let body = extraction_body(self.0.descriptor(), snapshot);
            let reply = self
                .0
                .bounded(self.0.descriptor(), &body, &attempt, GENERAL_LIMIT)
                .await
                .map_err(|failure| ExtractionFailure::Provider(failure.reason))?;
            let result = extraction(&reply.bytes, snapshot).map_err(ExtractionFailure::Provider)?;
            validate_body_assertions(&result).map_err(ExtractionFailure::Provider)?;
            Ok(result)
        })
    }
}

pub(crate) struct DiagnosticVerifier(Luna);
impl Verifier for DiagnosticVerifier {
    fn descriptor(&self) -> &Descriptor {
        self.0.descriptor()
    }
    fn qualified_for(&self, policy: &str) -> bool {
        if exact_muse(self.descriptor()) {
            policy == verification::MUSE_DIAGNOSTIC_POLICY
        } else {
            policy == verification::LUNA_DIAGNOSTIC_POLICY
        }
    }

    fn assess<'a>(
        &'a self,
        request: &'a verification::Request,
    ) -> verification::VerificationFuture<'a> {
        Box::pin(async move {
            if !self.qualified_for(request.policy) {
                return Err(failure(Failure::Unsupported, None));
            }
            let mut phase = self.descriptor().clone();
            phase.max_output_tokens = P4_OUTPUT;
            let body = wire::reading_body(&phase, request);
            let mut reply = self
                .0
                .bounded(
                    &phase,
                    &body,
                    &format!("{}-reading", request.attempt),
                    P4_LIMIT,
                )
                .await?;
            let reading = wire::decode_reading(&reply.bytes, request).map_err(|reason| {
                self.0
                    .validation_audit(request, "p4_reading", &reply.bytes, reason);
                failure(reason, Some(&reply))
            })?;
            let label = reading
                .label(&request.observation.input)
                .map_err(|reason| failure(reason, Some(&reply)))?;
            let proof = if let Some(Label::Relation { kind, .. }) = label {
                let body = wire::proof_body(&phase, request, &reading, kind);
                let proof = self
                    .0
                    .bounded(&phase, &body, &request.attempt, P4_LIMIT)
                    .await
                    .map_err(|mut error| {
                        error.input_tokens = sum(reply.input_tokens, error.input_tokens);
                        error.output_tokens = sum(reply.output_tokens, error.output_tokens);
                        error
                    })?;
                reply.input_tokens = sum(reply.input_tokens, proof.input_tokens);
                reply.output_tokens = sum(reply.output_tokens, proof.output_tokens);
                Some(proof.bytes)
            } else {
                None
            };
            let (combined, review) = wire::combine_reading(reading, proof.as_deref(), request)
                .map_err(|reason| {
                    self.0.validation_audit(
                        request,
                        "p4_proof",
                        proof.as_deref().unwrap_or(&[]),
                        reason,
                    );
                    failure(reason, Some(&reply))
                })?;
            self.0.audit(&request.attempt,json!({"state":"evidence_review","candidate_id":request.observation.input.pair.id,"checks":review}))?;
            reply.bytes = wire::scr_normalize(&combined, request).map_err(|reason| {
                self.0
                    .validation_audit(request, "p4_native_contract", &combined, reason);
                failure(reason, Some(&reply))
            })?;
            Ok(reply)
        })
    }
}

fn sum(a: Option<u64>, b: Option<u64>) -> Option<u64> {
    a?.checked_add(b?)
}

#[cfg(test)]
#[test]
fn graph_authentication_rejection_stops_the_session_without_exposing_response_text() {
    use super::{ai_config::AiConfigStore, secrets::tests::MemorySecretStore};
    use crate::{recall::testing::run, test_support::serve_once};
    let root = tempfile::tempdir().unwrap();
    let ai = AiService::new(
        AiConfigStore::new(root.path().join("ai.json")),
        Arc::new(MemorySecretStore::default()),
        None,
    );
    ai.set_credential("openai", "fixture-only-key").unwrap();
    let usage = Arc::new(StepUsage::new(120_000, 128));
    let providers = Providers::new(&ai, &usage, "openai").unwrap();
    let (endpoint, _observed) = serve_once(
        "/responses",
        "401 Unauthorized",
        "private provider detail".into(),
    );
    let result = run(providers
        .extractor
        .0
        .post(&endpoint, "fixture-attempt", &json!({})));
    assert_eq!(result.err().unwrap().reason, Failure::NotConfigured);
    assert_eq!(providers.throttle.get(), Some(&Failure::NotConfigured));
}

#[cfg(test)]
#[test]
fn live_p4_request_uses_the_byte_limit_before_the_token_preflight() {
    use super::{ai_config::AiConfigStore, secrets::tests::MemorySecretStore};
    let input = serde_json::from_str(include_str!(
        "../../../../../docs/architecture/cognitive-graph-v2/live-p4-wire-reproduction.json"
    ))
    .unwrap();
    let request = verification::Request {
        attempt: "offline".into(),
        policy: verification::LUNA_DIAGNOSTIC_POLICY,
        rubric: verification::rubric(crate::graph_v2::ontology::RelationKind::DependsOn),
        observation: classification::Observation {
            input,
            one: None,
            two: None,
            effective: None,
            route: None,
            failure: None,
            awaiting_verification: true,
        },
    };
    let root = tempfile::tempdir().unwrap();
    let ai = AiService::new(
        AiConfigStore::new(root.path().join("ai.json")),
        Arc::new(MemorySecretStore::default()),
        None,
    );
    let usage = Arc::new(StepUsage::new(120_000, 128));
    let providers = Providers::new(&ai, &usage, "openai").unwrap();
    let mut phase = providers.verifier.descriptor().clone();
    phase.max_output_tokens = P4_OUTPUT;
    let body = wire::reading_body(&phase, &request);
    assert!(body.to_string().len() + 4096 > P4_LIMIT);
    assert!(!fits_wire(&body, P4_LIMIT));
    assert!(fits_wire(&body, phase.max_input_bytes));
    assert_eq!(phase.max_input_bytes, 24_576);
    // No credentials/network: reaching credential validation proves this real
    // request passed the byte gate. Its token cap remains 12,288.
    let error = crate::recall::testing::run(providers.verifier.0.bounded(
        &phase,
        &body,
        "offline-wire-regression",
        P4_LIMIT,
    ))
    .err()
    .unwrap();
    assert_eq!(error.reason, Failure::NotConfigured);
    assert_eq!(usage.take(), (0, 0));
}

#[cfg(test)]
#[test]
fn graph_source_preserving_contract_rejects_title_pseudo_claims_and_reuses_historical_complete_projection(
) {
    let corpus: Vec<Value> = serde_json::from_slice(include_bytes!(
        "../../../../../docs/architecture/cognitive-graph-v2/semantic-audit-2026-11-23/corpus.json"
    ))
    .unwrap();
    let r = corpus.iter().find(|r| r["number"] == 2).unwrap();
    let mut e: Extraction = serde_json::from_value(r["payload"].clone()).unwrap();
    assert_eq!(
        validate_body_assertions(&e),
        Err(Failure::InvalidAssessment)
    );
    e.claims.remove(0);
    assert_eq!(validate_body_assertions(&e), Ok(()));
    use super::{ai_config::AiConfigStore, secrets::tests::MemorySecretStore};
    let root = tempfile::tempdir().unwrap();
    let ai = AiService::new(
        AiConfigStore::new(root.path().join("ai.json")),
        Arc::new(MemorySecretStore::default()),
        None,
    );
    let usage = Arc::new(StepUsage::new(120000, 128));
    let providers = Providers::new(&ai, &usage, "opencode").unwrap();
    assert!(providers
        .extractor
        .accepts_complete_projection(PREVIOUS_MUSE_EXTRACTOR));
    assert_eq!(providers.extractor.version(), MUSE_EXTRACTOR);
    assert!(!providers
        .extractor
        .accepts_complete_projection("unqualified-extractor"));
}
