//! Isolated replay of the saved P6-A development failures. Paid entry is ignored.
use super::*;
use crate::graph_v2::classification::{Answer, Outcome as Proposal};
use std::{sync::Mutex, time::Duration};

const CEILING: u64 = 1_000_000;
const INPUT_CAP: u64 = 24_576;
const SCR_P4_INPUT_CAP: u64 = 12_288;
const SCR_P4_OUTPUT_CAP: u32 = 2_048;
const PLAN: [(&str, Arm); 7] = [
    ("41", Arm::C),
    ("07", Arm::A),
    ("51", Arm::C),
    ("26", Arm::A),
    ("16", Arm::D),
    ("17", Arm::D),
    ("18", Arm::C),
];
const BASE: &str = "https://api.openai.com/v1/responses";
const APPROVAL_TOKEN: &str = "cg2-reliability-once-1-usd";

fn request_pair(chat: &Value, desc: &Descriptor) -> (Value, Value) {
    assert_eq!(chat["model"].as_str(), desc.revision.as_deref());
    assert_eq!(chat["max_completion_tokens"], desc.max_output_tokens);
    let schema = &chat["response_format"]["json_schema"];
    assert_eq!(schema["strict"], true);
    let mut count = json!({
        "model":chat["model"], "input":chat["messages"], "truncation":"disabled",
        "text":{"format":{"type":"json_schema","name":schema["name"],"strict":true,"schema":schema["schema"]}}
    });
    if let Some(effort) = chat.get("reasoning_effort") {
        count["reasoning"] = json!({"effort":effort});
    }
    let mut generation = count.clone();
    generation["max_output_tokens"] = json!(desc.max_output_tokens);
    generation["store"] = json!(false);
    generation["service_tier"] = json!("default");
    if crate::providers::graph_semantic::exact_luna(desc) {
        // Explicit-only caching without any breakpoints prevents cache writes.
        generation["prompt_cache_options"] = json!({"mode":"explicit"});
    }
    if let Some(temperature) = chat.get("temperature") {
        generation["temperature"] = temperature.clone();
    }
    (count, generation)
}

fn plan_cost(cfg: &Config) -> u128 {
    let bound = |d: &Descriptor| estimated_cost(d, INPUT_CAP, d.max_output_tokens.into());
    // At most one verification for each semantic case, one S2 in 07, 51, 16–18 and
    // 26, and one extraction on each of 05, 26 and 38.
    7 * bound(&cfg.verification) + 6 * bound(&cfg.s2) + 3 * bound(&cfg.extraction)
}

struct Responses<'a> {
    base: &'a str,
    retain_replies: bool,
    client: reqwest::Client,
    key: ApiKey,
    budget: &'a Budget,
    diagnostics: Mutex<Journal>,
}

fn reason_http(status: u16) -> Failure {
    match status {
        401 | 403 => Failure::NotConfigured,
        408 | 504 => Failure::Timeout,
        429 => Failure::Budget,
        _ => Failure::Unavailable,
    }
}
impl Responses<'_> {
    fn log(&self, event: Value) {
        self.diagnostics.lock().unwrap().append(event);
    }
    async fn post(
        &self,
        url: &str,
        attempt: &str,
        request: &Value,
    ) -> Result<Value, ProviderFailure> {
        if request["model"] != crate::providers::graph_semantic::LUNA_MODEL {
            return Err(fail(Failure::ModelMismatch));
        }
        if self.retain_replies {
            let operation = if url == self.base { "generation" } else { "input_count" };
            self.log(json!({"state":"dispatch_started","operation":operation,"attempt":attempt}));
        }
        let mut response = self
            .client
            .post(url)
            .timeout(Duration::from_secs(if url == self.base { 48 } else { 12 }))
            .bearer_auth(self.key.expose())
            .header("Idempotency-Key", attempt)
            .json(request)
            .send()
            .await
            .map_err(|error| {
                fail(if error.is_timeout() {
                    Failure::Timeout
                } else {
                    Failure::UnknownAttempt
                })
            })?;
        if !response.status().is_success() {
            self.log(
                json!({"state":"http_error","attempt":attempt,"code":response.status().as_u16()}),
            );
            return Err(fail(reason_http(response.status().as_u16())));
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|_| fail(Failure::UnknownAttempt))?
        {
            if bytes.len().saturating_add(chunk.len()) > 4 * 1024 * 1024 {
                return Err(fail(Failure::InvalidSchema));
            }
            bytes.extend(chunk);
        }
        serde_json::from_slice(&bytes).map_err(|e| fail(classification::decode_wire_error(&e)))
    }

    async fn send(
        &self,
        operation: &'static str,
        attempt: &str,
        desc: &Descriptor,
        chat: &Value,
    ) -> Result<Completion, ProviderFailure> {
        self.send_bounded(operation, attempt, desc, chat, INPUT_CAP).await
    }

    async fn send_bounded(
        &self,
        operation: &'static str,
        attempt: &str,
        desc: &Descriptor,
        chat: &Value,
        input_cap: u64,
    ) -> Result<Completion, ProviderFailure> {
        if !crate::providers::graph_semantic::exact_luna(desc)
            || chat["model"] != crate::providers::graph_semantic::LUNA_MODEL
        {
            return Err(fail(Failure::ModelMismatch));
        }
        if self.budget.stop_reason().is_some() {
            return Err(fail(Failure::Budget));
        }
        check_body(desc, chat)?;
        let (count, generation) = request_pair(chat, desc);
        let counted = self
            .post(
                &format!("{}/input_tokens", self.base),
                &format!("{attempt}-count"),
                &count,
            )
            .await?;
        let input = validate_count(&counted).map_err(fail)?;
        if input > input_cap {
            return Err(fail(Failure::Budget));
        }
        self.log(json!({"state":"input_counted","attempt":attempt,"operation":operation,
            "input_tokens":input,"output_bound":desc.max_output_tokens,"body_sha256":fingerprint(&generation)}));
        // The priced operation uses the same frozen, stateless input and strict
        // schema as the free provider count. Only generation controls differ.
        self.budget
            .counted_request(operation, attempt, desc, input, async {
                let response = self.post(self.base, attempt, &generation).await?;
                if response["service_tier"] != "default"
                    || response.pointer("/usage/input_tokens_details/cache_write_tokens")
                        .and_then(Value::as_u64).unwrap_or(0) != 0
                {
                    self.log(json!({"state":"unexpected_billing","attempt":attempt,
                        "service_tier":response["service_tier"],"usage":response["usage"]}));
                    return Err(fail(Failure::CostOverrun));
                }
                let completion = decode_completion(&response, desc)?;
                if self.retain_replies {
                    self.log(json!({"state":"structured_reply","attempt":attempt,
                        "operation":operation,"model":completion.reported_model,
                        "output":String::from_utf8_lossy(&completion.bytes)}));
                }
                Ok(completion)
            })
            .await
    }
}

fn validate_count(value: &Value) -> Result<u64, Failure> {
    if value["object"] != "response.input_tokens" {
        return Err(Failure::InvalidSchema);
    }
    let input = value["input_tokens"]
        .as_u64()
        .ok_or(Failure::InvalidSchema)?;
    if !(1..=INPUT_CAP).contains(&input) {
        return Err(Failure::Budget);
    }
    Ok(input)
}

fn decode_completion(response: &Value, desc: &Descriptor) -> Result<Completion, ProviderFailure> {
    let input_tokens = response["usage"]["input_tokens"].as_u64();
    let output_tokens = response["usage"]["output_tokens"].as_u64();
    let bad = |reason| ProviderFailure {
        reason,
        input_tokens,
        output_tokens,
    };
    let model = response["model"]
        .as_str()
        .ok_or_else(|| bad(Failure::InvalidSchema))?;
    if Some(model) != desc.revision.as_deref() {
        return Err(bad(Failure::ModelMismatch));
    }
    match response["status"].as_str() {
        Some("completed") => {}
        Some("incomplete") if response["incomplete_details"]["reason"] == "max_output_tokens" => {
            return Err(bad(Failure::Truncated))
        }
        Some("incomplete") if response["incomplete_details"]["reason"] == "content_filter" => {
            return Err(bad(Failure::Refused))
        }
        _ => return Err(bad(Failure::InvalidAssessment)),
    }
    let output = response["output"]
        .as_array()
        .ok_or_else(|| bad(Failure::InvalidSchema))?;
    let mut content = None;
    for item in output {
        match item["type"].as_str() {
            Some("reasoning") => continue,
            Some("message") if item["role"] == "assistant" => {}
            _ => return Err(bad(Failure::InvalidSchema)),
        }
        for part in item["content"]
            .as_array()
            .ok_or_else(|| bad(Failure::InvalidSchema))?
        {
            match part["type"].as_str() {
                Some("refusal") => return Err(bad(Failure::Refused)),
                Some("output_text") if content.is_none() => content = part["text"].as_str(),
                _ => return Err(bad(Failure::InvalidSchema)),
            }
        }
    }
    Ok(Completion {
        bytes: content
            .ok_or_else(|| bad(Failure::InvalidSchema))?
            .as_bytes()
            .to_vec(),
        reported_model: model.to_owned(),
        input_tokens,
        output_tokens,
    })
}

struct Reasoner<'a> {
    wire: &'a Responses<'a>,
    descriptor: Descriptor,
}
impl Provider for Reasoner<'_> {
    fn descriptor(&self) -> &Descriptor {
        &self.descriptor
    }
    fn classify<'a>(
        &'a self,
        request: &'a classification::Request,
    ) -> crate::async_util::BoxFuture<'a, Result<Completion, ProviderFailure>> {
        Box::pin(async move {
            if request.stage != Stage::Two || request.inputs.len() != 1 {
                return Err(fail(Failure::Unsupported));
            }
            let chat =
                crate::providers::graph_semantic::body(&self.descriptor, request).map_err(fail)?;
            let response = self.wire
                .send("system_two", &request.id, &self.descriptor, &chat)
                .await?;
            crate::providers::graph_semantic::normalize_scr(response, request)
        })
    }
}

struct SavedOne {
    descriptor: Descriptor,
    judgement: Option<classification::Semantic>,
}
impl Provider for SavedOne {
    fn descriptor(&self) -> &Descriptor {
        &self.descriptor
    }
    fn classify<'a>(
        &'a self,
        request: &'a classification::Request,
    ) -> crate::async_util::BoxFuture<'a, Result<Completion, ProviderFailure>> {
        Box::pin(async move {
            let prior = self
                .judgement
                .as_ref()
                .ok_or_else(|| fail(Failure::Unsupported))?;
            if request.stage != Stage::One || request.inputs.len() != 1 {
                return Err(fail(Failure::Unsupported));
            }
            let Verdict::Classified(Label::Relation { kind, direction }) = prior.judgement.verdict
            else {
                return Err(fail(Failure::InvalidAssessment));
            };
            let answer = Answer {
                drex_scores: None,
                reading: None,
                candidate_id: request.inputs[0].pair.id.clone(),
                outcome: Proposal::Relation,
                kind: Some(kind),
                direction: Some(direction),
                evidence: vec![],
                applicability: vec![],
                confidence: prior.judgement.confidence.self_reported,
                uncertainties: prior.judgement.uncertainties.clone(),
                competing_kinds: prior.judgement.competing_kinds.clone(),
                reason: prior.reason,
            };
            Ok(Completion {
                bytes: json!({"answers":[answer]}).to_string().into_bytes(),
                reported_model: self.descriptor.model.clone(),
                input_tokens: Some(0),
                output_tokens: Some(0),
            })
        })
    }
}

struct Judge<'a> {
    wire: &'a Responses<'a>,
    descriptor: Descriptor,
    // The receipt is scoped to this isolated run. The bootstrap call is also
    // the first evaluated case and is consumed once by the native writer.
    qualified: AtomicBool,
    first: Mutex<Option<(String, Completion)>>,
}
impl Judge<'_> {
    async fn call(&self, request: &verification::Request) -> Result<Completion, ProviderFailure> {
        let desc = scr_verifier_descriptor(&self.descriptor);
        let chat = verifier_wire::reading_body(&desc, request);
        let mut response = self
            .wire
            .send_bounded("verification_reading", &format!("{}-reading", request.attempt),
                &desc, &chat, SCR_P4_INPUT_CAP)
            .await?;
        let failed = |reason, completion: &Completion| ProviderFailure {
            reason, input_tokens: completion.input_tokens, output_tokens: completion.output_tokens,
        };
        let reading = verifier_wire::decode_reading(&response.bytes, request)
            .map_err(|reason| failed(reason, &response))?;
        let label = reading.label(&request.observation.input)
            .map_err(|reason| failed(reason, &response))?;
        self.wire.log(json!({"state":"independent_reading","attempt":request.attempt,"reading":reading,"label":label}));
        let proof_reply = if let Some(Label::Relation { kind, .. }) = label {
            let chat = verifier_wire::proof_body(&desc, request, &reading, kind);
            let proof = self.wire.send_bounded("verification", &request.attempt,
                &desc, &chat, SCR_P4_INPUT_CAP).await.map_err(|mut failure| {
                    failure.input_tokens = sum_usage(response.input_tokens, failure.input_tokens);
                    failure.output_tokens = sum_usage(response.output_tokens, failure.output_tokens);
                    failure
                })?;
            response.input_tokens = sum_usage(response.input_tokens, proof.input_tokens);
            response.output_tokens = sum_usage(response.output_tokens, proof.output_tokens);
            Some(proof.bytes)
        } else {
            None
        };
        let (combined, review) = verifier_wire::combine_reading(reading, proof_reply.as_deref(), request)
            .map_err(|reason| failed(reason, &response))?;
        response.bytes = combined;
        self.wire.log(
            json!({"state":"independent_reply","attempt":request.attempt,
            "decision":verifier_wire::scr_selection(&response.bytes, request),"review":review}),
        );
        response.bytes = verifier_wire::scr_normalize(&response.bytes, request).map_err(|reason| {
            ProviderFailure {
                reason,
                input_tokens: response.input_tokens,
                output_tokens: response.output_tokens,
            }
        })?;
        Ok(response)
    }
    async fn bootstrap(&self, request: &verification::Request) -> Result<(), ProviderFailure> {
        let first = self.call(request).await?;
        *self.first.lock().unwrap() = Some((fingerprint(request), first));
        self.qualified.store(true, Ordering::SeqCst);
        Ok(())
    }
}

fn scr_verifier_descriptor(descriptor: &Descriptor) -> Descriptor {
    let mut bounded = descriptor.clone();
    assert_eq!(bounded.max_output_tokens, 2 * SCR_P4_OUTPUT_CAP);
    bounded.max_output_tokens = SCR_P4_OUTPUT_CAP;
    bounded
}

fn sum_usage(a: Option<u64>, b: Option<u64>) -> Option<u64> {
    let (a,b) = a.zip(b)?;
    a.checked_add(b)
}
impl Verifier for Judge<'_> {
    fn descriptor(&self) -> &Descriptor {
        &self.descriptor
    }
    fn qualified_for(&self, policy: &str) -> bool {
        policy == verification::POLICY && self.qualified.load(Ordering::SeqCst)
    }
    fn assess<'a>(
        &'a self,
        request: &'a verification::Request,
    ) -> verification::VerificationFuture<'a> {
        Box::pin(async move {
            let first = self.first.lock().unwrap().take();
            if let Some((key, response)) = first {
                if fingerprint(request) != key {
                    return Err(fail(Failure::InvalidSource));
                }
                return Ok(response);
            }
            self.call(request).await
        })
    }
}

fn archived<'a>(events: &'a [Value], case: &str, arm: Arm) -> &'a Value {
    let arm = json!(arm);
    events
        .iter()
        .find(|event| {
            event["stage"] == "candidate_decision"
                && event["case"] == case
                && event["arm"] == arm
                && event["slots"] == json!([0, 0])
        })
        .expect("saved candidate")
}

fn isolated(root: &Path, original: &Path, case: &str, suffix: &str) -> Lab {
    let file = format!("{case}-{suffix}.sqlite");
    assert!(!original.join(format!("{file}-wal")).exists());
    let target = root.join(format!("{case}.sqlite"));
    fs::copy(original.join(&file), &target).expect("copy archived synthetic project");
    Lab {
        store: CaptureStore::open(&target).unwrap(),
    }
}

fn archive_grants(original: &Path) {
    for (case, arm) in PLAN {
        let suffix = if matches!(case, "07" | "41" | "51") {
            format!("{arm:?}")
        } else {
            "shared".into()
        };
        let file = original.join(format!("{case}-{suffix}.sqlite"));
        let conn =
            rusqlite::Connection::open_with_flags(file, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
                .unwrap();
        let project: String = conn
            .query_row(
                "SELECT id FROM projects WHERE name='Synthetic quality development'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(conn.query_row::<bool, _, _>(
            "SELECT EXISTS (SELECT 1 FROM cg2_verification_permissions WHERE project_id=?1 AND provider='openai' AND enabled=1)",
            [&project], |row| row.get(0)
        ).unwrap());
    }
}

fn sources(store: &CaptureStore, case: &Case<'_>) -> (String, [Snapshot; 2]) {
    let projects = store.list_projects(false).unwrap();
    let mut synthetic = projects
        .into_iter()
        .filter(|p| p.name == "Synthetic quality development");
    let project = synthetic.next().expect("one archived synthetic project").id;
    assert!(synthetic.next().is_none());
    let graph = store.project_graph(&project).unwrap();
    let snapshots = std::array::from_fn(|index| {
        let title = ["Source A", "Source B"][index];
        let object = graph.objects.iter().find(|o| o.title == title).unwrap();
        let source = store.graph_claim_source(&project, &object.id).unwrap();
        let snapshot = source.snapshot().clone();
        assert_eq!(snapshot.body, [case.a.join("\n"), case.b.join("\n")][index]);
        snapshot
    });
    (project, snapshots)
}

fn fail_case(wire: &Responses<'_>, case: &str, stage: &str, failure: Failure) {
    wire.log(json!({"state":"stage_failure","case":case,"stage":stage,"reason":failure}));
}

async fn reextract(
    wire: &Responses<'_>,
    cfg: &Config,
    lab: &Lab,
    case: &Case<'_>,
    project: &str,
    snapshot: &Snapshot,
) -> Option<Extraction> {
    let source = lab
        .store
        .graph_claim_source(project, &snapshot.key.object.0)
        .unwrap();
    assert_eq!(fingerprint(source.snapshot()), fingerprint(snapshot));
    let payload = json!({"title":snapshot.title,"body":snapshot.body}).to_string();
    let request = structured_body(
        &cfg.extraction,
        EXTRACT_INSTRUCTIONS,
        &payload,
        "cg2_extraction",
        extraction_schema(),
    );
    let id = format!("p6a-reliability-{}-extraction-b", case.id);
    let result = wire
        .send("extraction", &id, &cfg.extraction, &request)
        .await;
    let raw = match result {
        Ok(response) => response.bytes,
        Err(error) => {
            fail_case(wire, case.id, "extraction", error.reason);
            return None;
        }
    };
    let extracted = match extraction(&raw, snapshot) {
        Ok(value) => value,
        Err(failure) => {
            fail_case(wire, case.id, "extraction", failure);
            return None;
        }
    };
    let grade = extraction_grade(&extracted, &case.b);
    let published = lab
        .store
        .save_graph_claims(&source, "cg2.extraction.reliability.2", extracted)
        .unwrap();
    wire.log(json!({"state":"extraction_result","case":case.id,"grade":grade,"extraction":published.extraction}));
    Some(published.extraction)
}

async fn verify_case(
    wire: &Responses<'_>,
    judge: &Judge<'_>,
    lab: &Lab,
    case: &str,
    run_id: &str,
    observation: &Observation,
) -> Value {
    let stop = AtomicBool::new(false);
    let input = &observation.input;
    let bootstrap_proposal = verification::proposal(observation).filter(|(kind, direction, _)| {
        !judge.qualified_for(verification::POLICY)
            && verification::applicability_block(observation, *kind, *direction).is_none()
    });
    if let Some((kind, direction, evidence)) = bootstrap_proposal {
        assert!(verification::grounding(observation, &evidence));
        let preflight = lab
            .store
            .verify_relation(run_id, &input.pair.id, None, &stop)
            .await
            .unwrap();
        if preflight.reason != Reason::ProviderUnavailable {
            let output = json!({"state":"decision","case":case,"status":preflight.status,
                "reason":preflight.reason,"edge":preflight.edge,"preflight":true});
            wire.log(output.clone());
            return output;
        }
        assert_eq!(
            fingerprint(&preflight.observation),
            fingerprint(observation)
        );

        // Match the native durable attempt exactly. The response is used for
        // this case after normal source, consent and writer admission checks.
        let base = fingerprint(&(
            run_id,
            &input.pair.id,
            &judge.descriptor,
            verification::POLICY,
        ));
        let attempt = fingerprint(&(&base, 0u32));
        let request = verification::Request {
            attempt,
            policy: verification::POLICY,
            rubric: verification::rubric(kind),
            observation: observation.clone(),
        };
        if let Err(error) = judge.bootstrap(&request).await {
            fail_case(wire, case, "verification", error.reason);
            let output = json!({"state":"decision","case":case,"status":Status::Deferred,
                "reason":"bootstrap_failed","failure":error.reason,"edge":preflight.edge});
            wire.log(output.clone());
            return output;
        }
    }
    let result = lab
        .store
        .verify_relation(run_id, &input.pair.id, Some(judge), &stop)
        .await
        .unwrap();
    let attempts = lab
        .store
        .verification_attempts(&input.a.snapshot.key.project.0, run_id, &input.pair.id)
        .unwrap();
    let output = json!({"state":"decision","case":case,"status":result.status,
        "reason":result.reason,"edge":result.edge,"attempts":attempts,"partial":result.partial});
    wire.log(output.clone());
    output
}

async fn reason_case(
    wire: &Responses<'_>,
    judge: &Judge<'_>,
    reasoner: &Reasoner<'_>,
    lab: &Lab,
    case: &Case<'_>,
    input: Input,
    prior: Option<classification::Semantic>,
) {
    let stop = AtomicBool::new(false);
    let has_prior = prior.is_some();
    let one = SavedOne {
        descriptor: graph_drex::descriptor(),
        judgement: prior,
    };
    let arm = if has_prior { Arm::C } else { Arm::B };
    let mut policy = policy(arm, None, false);
    policy.max_requests = 4;
    let project = input.a.snapshot.key.project.0.clone();
    let coverage = input.coverage.clone();
    let run_id = lab
        .store
        .begin_semantic_run(
            &format!("quality/reliability/{}/{}", verification::POLICY, case.id),
            &project,
            &[input],
            coverage,
            &policy,
            one.descriptor(),
            reasoner.descriptor(),
        )
        .unwrap();
    let stages: &[_] = if has_prior {
        &[Stage::One, Stage::Two]
    } else {
        &[Stage::Two]
    };
    let report = execute_stages(&lab.store, &run_id, &one, reasoner, &stop, stages)
        .await
        .unwrap();
    let observation = &report.observations[0];
    wire.log(
        json!({"state":"classification_result","case":case.id,"accounting":report.accounting,
        "observation":observation,"p4_received":observation.awaiting_verification}),
    );
    if wire.budget.stop_reason().is_none() {
        verify_case(wire, judge, lab, case.id, &run_id, observation).await;
    } else {
        wire.log(
            json!({"state":"decision","case":case.id,"status":Status::Deferred,
            "reason":wire.budget.stop_reason()}),
        );
    }
}

async fn targeted(
    wire: &Responses<'_>,
    cfg: &Config,
    root: &Path,
    original: &Path,
    events: &[Value],
) {
    let judge = Judge {
        wire,
        descriptor: cfg.verification.clone(),
        qualified: AtomicBool::new(false),
        first: Mutex::new(None),
    };
    let reasoner = Reasoner {
        wire,
        descriptor: cfg.s2.clone(),
    };
    let data = cases();
    for (id, arm) in PLAN.into_iter().chain([("05", Arm::A), ("38", Arm::A)]) {
        if let Some(reason) = wire.budget.stop_reason() {
            wire.log(json!({"state":"stopped","before_case":id,"reason":reason}));
            return;
        }
        wire.budget.scope(id, None);
        let case = data.iter().find(|c| c.id == id).unwrap();
        let archived_run = matches!(id, "41" | "07" | "51");
        let suffix = if archived_run {
            format!("{arm:?}")
        } else {
            "shared".to_owned()
        };
        let lab = isolated(root, original, id, &suffix);
        let (project, snapshots) = sources(&lab.store, case);
        if matches!(id, "05" | "38") {
            reextract(wire, cfg, &lab, case, &project, &snapshots[1]).await;
            continue;
        }
        let event = archived(events, id, arm);
        let mut observation: Observation =
            serde_json::from_value(event["observation"].clone()).unwrap();
        assert_eq!(
            fingerprint(&observation.input.a.snapshot),
            fingerprint(&snapshots[0])
        );
        assert_eq!(
            fingerprint(&observation.input.b.snapshot),
            fingerprint(&snapshots[1])
        );
        if archived_run {
            let run_id = event["verification"]["run"].as_str().unwrap();
            if matches!(id, "07" | "51") {
                let (kind, direction, _) = verification::proposal(&observation).unwrap();
                assert!(verification::applicability_block(&observation, kind, direction).is_some());
                verify_case(wire, &judge, &lab, id, run_id, &observation).await;
                wire.log(json!({"state":"fresh_reasoning_after_legacy_veto","case":id}));
                reason_case(
                    wire,
                    &judge,
                    &reasoner,
                    &lab,
                    case,
                    observation.input,
                    observation.one,
                )
                .await;
            } else {
                verify_case(wire, &judge, &lab, id, run_id, &observation).await;
            }
        } else if id == "26" {
            if let Some(fresh) = reextract(wire, cfg, &lab, case, &project, &snapshots[1]).await {
                // The reference requires the conclusion, not the repeated
                // measurement. Keep extraction failures separate from P3/P4.
                let mut conclusion = fresh.claims.iter().filter(|claim| {
                    claim.statement.contains("смяна") && claim.statement.contains("200")
                });
                let target = conclusion.next();
                if let Some(claim) = target.filter(|_| {
                    conclusion.next().is_none() && fresh.status == ExtractionStatus::Complete
                }) {
                    let input = &mut observation.input;
                    input.b.claim = claim.clone();
                    input.pair.b = claim.id.clone();
                    input.pair.id = fingerprint(&("reliability", id, &input.pair.a, &input.pair.b));
                    input.b.publication = fingerprint(&fresh);
                    input.b.extraction = fresh;
                    input.project_epoch = lab.store.get_project(&project).unwrap().updated_at;
                    wire.log(
                        json!({"state":"extraction_fidelity","case":id,"distinct_conclusion":true}),
                    );
                    reason_case(wire, &judge, &reasoner, &lab, case, observation.input, None).await;
                } else {
                    wire.log(json!({"state":"extraction_fidelity","case":id,"distinct_conclusion":false}));
                    wire.log(json!({"state":"decision","case":id,"status":Status::Deferred,"reason":"unresolved_extraction"}));
                }
            }
        } else {
            let prior = observation.one.expect("saved disputed Drex result");
            reason_case(
                wire,
                &judge,
                &reasoner,
                &lab,
                case,
                observation.input,
                Some(prior),
            )
            .await;
        }
    }
    wire.log(json!({"state":"finished","budget_stop":wire.budget.stop_reason()}));
}

fn journal(path: &Path) -> Journal {
    Journal(
        OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(path)
            .unwrap(),
    )
}

#[test]
#[ignore = "one approved $1 live reliability run"]
fn p6a_reliability_live() {
    assert_eq!(
        verification::POLICY,
        "cg2.evidence.2",
        "historical one-run authorization"
    );
    assert_eq!(
        std::env::var("ARTHUR_CG2_RELIABILITY_APPROVAL").as_deref(),
        Ok(APPROVAL_TOKEN)
    );
    let cfg = config();
    Budget::validate_config(&cfg);
    let maximum = plan_cost(&cfg);
    assert_eq!(maximum, 833_948);
    assert!(maximum <= CEILING.into());
    let original = PathBuf::from(std::env::var_os("ARTHUR_CG2_RELIABILITY_ARCHIVE").unwrap());
    let events_bytes = fs::read(original.join("events.jsonl")).unwrap();
    archive_grants(&original);
    assert_eq!(
        crate::graph_v2::benchmark::digest(&events_bytes),
        "521ecd2b82e1f8a293852a80b8c78eaa3cab4d898768ee4c15291b765e722b26"
    );
    let events: Vec<Value> = std::str::from_utf8(&events_bytes)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let root = PathBuf::from(std::env::var_os("ARTHUR_CG2_RELIABILITY_RUN_DIR").unwrap());
    let env = PathBuf::from(std::env::var_os("ARTHUR_P6A_ENV_FILE").unwrap());
    let (key, _) = dotenv(&env).expect("scoped provider credential file");
    new_run_directory(APPROVAL, &root).expect("fresh private output directory");
    let budget = Budget::with_ceiling(&root, CEILING);
    let wire = Responses {
        base: BASE,
        retain_replies: false,
        client: reqwest::Client::builder()
            .timeout(Duration::from_secs(55))
            .connect_timeout(Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .build()
            .unwrap(),
        key,
        budget: &budget,
        diagnostics: Mutex::new(journal(&root.join("events.jsonl"))),
    };
    wire.log(json!({"state":"started","ceiling_microusd":CEILING,"request_input_cap":INPUT_CAP,
        "worst_case_microusd":maximum,"endpoint":"responses","reasoning":"medium","saved_corpus":"680c6a1"}));
    run(targeted(&wire, &cfg, &root, &original, &events));
}

#[test]
fn counted_responses_freezes_prompt_schema_model_and_reserves_the_target_schedule() {
    let cfg = config();
    assert_eq!(plan_cost(&cfg), 833_948);
    for desc in [&cfg.verification, &cfg.extraction, &cfg.s2] {
        let chat = structured_body(
            desc,
            "system",
            "synthetic",
            "audit",
            json!({"type":"object"}),
        );
        let (count, mut generation) = request_pair(&chat, desc);
        assert_eq!(generation["max_output_tokens"], desc.max_output_tokens);
        assert_eq!(generation["input"], chat["messages"]);
        assert_eq!(
            generation["text"]["format"]["schema"],
            chat["response_format"]["json_schema"]["schema"]
        );
        for generation_only in ["max_output_tokens", "store", "service_tier"] {
            generation
                .as_object_mut()
                .unwrap()
                .remove(generation_only)
                .unwrap();
        }
        assert_eq!(
            generation.as_object_mut().unwrap().remove("temperature"),
            chat.get("temperature").cloned()
        );
        assert_eq!(generation, count);
    }
    for (value, expected) in [
        (24_576, Ok(24_576)),
        (24_577, Err(Failure::Budget)),
        (0, Err(Failure::Budget)),
    ] {
        assert_eq!(
            validate_count(&json!({"object":"response.input_tokens","input_tokens":value})),
            expected
        );
    }
    let tmp = tempfile::tempdir().unwrap();
    let budget = Budget::with_ceiling(tmp.path(), CEILING);
    let blocked = run(budget.counted_request(
        "verification",
        "rejected",
        &cfg.verification,
        24_577,
        async {
            panic!("oversize request must never dispatch");
        },
    ));
    assert_eq!(blocked.err().unwrap().reason, Failure::Budget);
    let uncounted = run(
        budget.request("verification", "unproven", &cfg.verification, async {
            panic!("whole-context reservation exceeds the $1 ceiling");
        }),
    );
    assert_eq!(uncounted.err().unwrap().reason, Failure::Budget);
}

#[path = "graph_qualification.rs"]
mod qualification;

#[path = "graph_p6b.rs"]
mod graph_p6b;
