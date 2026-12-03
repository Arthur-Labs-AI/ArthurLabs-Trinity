//! The prepared six-case targeted qualification, with shared standing spend.
use super::*;

const RUN_LIMIT: u64 = 650_000;
const POS_EXT: &str = "bg-report-extension";
const POS_SUPPORT: &str = "bg-en-support";
const OVERLAP: &str = "en-ambiguous";
const ALL: [&str; 6] = [POS_EXT, POS_SUPPORT, OVERLAP, "17", "26", "41"];
const FRESH: [&str; 3] = ["17", "26", "41"];
const V6_EVENTS: &str = "cffb62e10918c23de4eafefff6a2db6a6363a9fa1ef2eef10fcb79edd7816ff5";

fn archived_scr_inputs(root: &Path, archive: &Path, ids: &[&'static str]) -> Vec<Focal> {
    let bytes = fs::read(archive.join("events.jsonl")).unwrap();
    assert_eq!(crate::graph_v2::benchmark::digest(&bytes), V6_EVENTS);
    let events = std::str::from_utf8(&bytes)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .collect::<Vec<_>>();
    let data = cases();
    let inspection = tempfile::tempdir().unwrap();
    ids.iter()
        .map(|&id| {
            let case = data.iter().find(|case| case.id == id).unwrap();
            let edge = &events
                .iter()
                .find(|event| event["state"] == "decision" && event["case"] == id)
                .unwrap()["edge"];
            let saved: Observation = serde_json::from_value(edge["observation"].clone()).unwrap();
            saved.input.validate().unwrap();
            let name = format!("{id}.sqlite");
            assert!(!archive.join(format!("{name}-wal")).exists());
            let inspected = inspection.path().join(&name);
            fs::copy(archive.join(name), &inspected).unwrap();
            let original = Lab {
                store: CaptureStore::open(&inspected).unwrap(),
            };
            let (project, snapshots) = sources(&original.store, case);
            for (snapshot, side) in snapshots.iter().zip([&saved.input.a, &saved.input.b]) {
                assert_eq!(fingerprint(snapshot), fingerprint(&side.snapshot));
                let projection = original
                    .store
                    .current_graph_claims(&project, &snapshot.key.object.0)
                    .unwrap()
                    .unwrap();
                assert_eq!(fingerprint(&projection.extraction), side.publication);
            }

            // Publish exact claims into a new synthetic project through the P1
            // writer. The new revision identities keep old graph edges and prior
            // attempt accounting out of the qualification database.
            let lab = Lab {
                store: CaptureStore::open(&root.join(format!("{id}.sqlite"))).unwrap(),
            };
            let identity = OPTIONS[0].identity("2026-11-20T00:00:00Z".into());
            let project = lab
                .store
                .create_graph_project("Synthetic semantic qualification", &identity, false)
                .unwrap()
                .id;
            lab.store
                .set_semantic_permission(&project, "openai", &Stage::Two, true)
                .unwrap();
            lab.store
                .set_verifier_permission(&project, "openai", true)
                .unwrap();
            if id == "17" {
                lab.store
                    .set_semantic_permission(&project, "drex", &Stage::One, true)
                    .unwrap();
                assert!(saved.one.is_some());
            }
            let objects = [&saved.input.a, &saved.input.b].map(|side| {
                let id = lab.object(&project, "idea", &side.snapshot.title, &side.snapshot.body);
                let source = lab.store.graph_claim_source(&project, &id).unwrap();
                let mut extraction = side.extraction.clone();
                extraction.key = source.snapshot().key.clone();
                lab.store
                    .save_graph_claims(&source, "cg2.fixture.saved-scr.1", extraction)
                    .unwrap();
                id
            });
            let found = lab
                .store
                .discover_graph_candidates(
                    &project,
                    &objects[0],
                    &Default::default(),
                    &AtomicBool::new(false),
                )
                .unwrap();
            let input = lab
                .store
                .classification_inputs(&found, BENCHMARK_POLICY)
                .unwrap()
                .into_iter()
                .find(|input| {
                    [&input.a, &input.b]
                        .into_iter()
                        .zip([&saved.input.a, &saved.input.b])
                        .all(|(republished, original)| {
                            let mut claim = republished.claim.clone();
                            claim.id = original.claim.id.clone();
                            republished.snapshot.body == original.snapshot.body
                                && fingerprint(&claim) == fingerprint(&original.claim)
                        })
                })
                .expect("same selected claims on new synthetic revisions");
            input.validate().unwrap();
            Focal {
                id,
                input,
                run: None,
                proposed: label(saved.effective.as_ref()),
                expected: Some(case.gold(0, 0)),
                prior: saved.one,
            }
        })
        .collect()
}

fn choices() -> Vec<String> {
    let selected: Vec<_> = std::env::var("ARTHUR_CG2_STANDING_CASES")
        .unwrap_or_else(|_| ALL.join(","))
        .split(',')
        .map(str::to_owned)
        .collect();
    assert!(!selected.is_empty() && selected.iter().all(|id| ALL.contains(&id.as_str())));
    assert_eq!(
        selected.iter().collect::<BTreeSet<_>>().len(),
        selected.len()
    );
    selected
}

fn selected_plan(root: &Path, archive: &Path, cfg: &Config, selected: &[String]) -> Vec<Focal> {
    let pos = |kind| {
        Some(Label::Relation {
            kind,
            direction: Direction::AToB,
        })
    };
    let mut plan = Vec::new();
    if selected.iter().any(|id| id == POS_EXT) {
        plan.push(fixture(
            root,
            POS_EXT,
            (
                "Измерванията от април отчитат спад от 3 kPa при затворен вентил.",
                "отчитат спад от 3 kPa",
            ),
            (
                "Измерванията от април отчитат спад от 3 kPa.",
                "отчитат спад от 3 kPa",
            ),
            RelationKind::Extends,
            pos(RelationKind::Extends),
            cfg,
        ));
    }
    if selected.iter().any(|id| id == POS_SUPPORT) {
        plan.push(fixture(
            root,
            POS_SUPPORT,
            (
                "Тестовете на помпа P9 показаха поток при ниско налягане.",
                "показаха поток",
            ),
            ("Pump P9 can sustain flow at low pressure.", "sustain flow"),
            RelationKind::Supports,
            pos(RelationKind::Supports),
            cfg,
        ));
    }
    if selected.iter().any(|id| id == OVERLAP) {
        let (a, b, kind, _) = CONTRASTS[4];
        plan.push(fixture(root, OVERLAP, a, b, kind, None, cfg));
    }
    let ids = FRESH
        .into_iter()
        .filter(|id| selected.iter().any(|value| value == id))
        .collect::<Vec<_>>();
    plan.extend(archived_scr_inputs(root, archive, &ids));
    check_grants(root, &plan);
    assert_eq!(plan.len(), selected.len());
    plan
}

fn schedule(cfg: &Config, selected: &[String]) -> u64 {
    let full = |d: &Descriptor| estimated_cost(d, INPUT_CAP, d.max_output_tokens.into()) as u64;
    let verifier = scr_verifier_descriptor(&cfg.verification);
    Budget::validate_counted_descriptor(&verifier);
    let stage = estimated_cost(
        &verifier,
        SCR_P4_INPUT_CAP,
        verifier.max_output_tokens.into(),
    ) as u64;
    selected.len() as u64 * 2 * stage
        + selected
            .iter()
            .filter(|case| FRESH.contains(&case.as_str()))
            .count() as u64
            * full(&cfg.s2)
}

fn material(cfg: &Config) -> String {
    fingerprint(&(
        verifier_operation_key(cfg),
        include_str!("../graph_v2/semantic_representation.rs"),
        include_str!("graph_scr.rs"),
        include_str!("graph_standing_qualification.rs"),
        include_str!("graph_quality_budget.rs"),
        include_str!("../graph_v2/classification.rs"),
        include_str!("graph_reliability.rs"),
    ))
}

#[test]
#[ignore = "offline validation of the exact standing qualification inputs"]
fn p6a_standing_plan_dry() {
    let root = tempfile::tempdir().unwrap();
    let cfg = config();
    let archive = PathBuf::from(std::env::var_os("ARTHUR_CG2_QUALIFICATION_ARCHIVE").unwrap());
    Budget::validate_config(&cfg);
    let selected = ALL.map(str::to_owned);
    assert_eq!(schedule(&cfg, &selected), 602_112);
    let plan = selected_plan(root.path(), &archive, &cfg, &selected);
    assert_eq!(plan.len(), 6);
    assert_eq!(plan.iter().filter(|f| f.run.is_none()).count(), 3);
    for focal in &plan {
        if focal.id == "17" {
            let store = CaptureStore::open(&root.path().join("17.sqlite")).unwrap();
            let one = SavedOne {
                descriptor: graph_drex::descriptor(),
                judgement: focal.prior.clone(),
            };
            let two = FixtureProposal(&cfg.s2, focal.expected.unwrap());
            let run_id = store
                .begin_semantic_run(
                    "quality/scr/permission-preflight",
                    &focal.input.a.snapshot.key.project.0,
                    std::slice::from_ref(&focal.input),
                    focal.input.coverage.clone(),
                    &policy(Arm::C, None, false),
                    one.descriptor(),
                    two.descriptor(),
                )
                .unwrap();
            let stop = AtomicBool::new(false);
            let report = run(execute_stages(
                &store,
                &run_id,
                &one,
                &two,
                &stop,
                &[Stage::One, Stage::Two],
            ))
            .unwrap();
            assert!(report.observations[0].one.is_some());
            assert_eq!(
                label(report.observations[0].effective.as_ref()),
                focal.expected
            );
        }
        if FRESH.contains(&focal.id) {
            let staged = classification::Request {
                id: "offline-scr-admission".into(),
                stage: Stage::Two,
                inputs: vec![focal.input.clone()],
                prior: vec![focal.prior.clone().filter(|_| focal.id == "17")],
                reasons: vec![vec![]],
            };
            let chat = crate::providers::graph_semantic::body(&cfg.s2, &staged).unwrap();
            assert!(check_body(&cfg.s2, &chat).is_ok());
        }
        let kind = match focal.expected.or(focal.proposed).unwrap() {
            Label::Relation { kind, .. } => kind,
            _ => RelationKind::DependsOn,
        };
        let observation = Observation {
            input: focal.input.clone(),
            one: None,
            two: None,
            effective: None,
            route: None,
            failure: None,
            awaiting_verification: false,
        };
        let request = verification::Request {
            attempt: "offline-admission".into(),
            policy: verification::POLICY,
            rubric: verification::rubric(kind),
            observation,
        };
        let desc = scr_verifier_descriptor(&cfg.verification);
        let body = verifier_wire::reading_body(&desc, &request);
        assert!(
            check_body(&desc, &body).is_ok(),
            "P4 wire cap violated for {}, wire size {}",
            focal.id,
            serde_json::to_vec(&body).unwrap().len()
        );
        let (slots, scope) = (
            serde_json::json!({"assertion":0,"additional_assertions":[]}),
            "applicable",
        );
        let decoded = verifier_wire::decode_reading(&serde_json::to_vec(&json!({
            "reading":{"a":slots,"b":slots,"link":"same_proposition_refined","scope":scope,"reference_side":"a"}
        })).unwrap(), &request).unwrap();
        let proof = verifier_wire::proof_body(&desc, &request, &decoded, kind);
        assert!(check_body(&desc, &proof).is_ok());
    }
}

#[test]
#[ignore = "metered P6-A standing qualification, requires the durable common ledger"]
fn p6a_standing_live() {
    assert_eq!(
        std::env::var("ARTHUR_CG2_STANDING").as_deref(),
        Ok("p6a-standing-5-usd-v1")
    );
    let cfg = config();
    Budget::validate_config(&cfg);
    let selected = choices();
    let worst = schedule(&cfg, &selected);
    assert!(worst <= RUN_LIMIT);
    let archive = PathBuf::from(std::env::var_os("ARTHUR_CG2_QUALIFICATION_ARCHIVE").unwrap());
    let root = PathBuf::from(std::env::var_os("ARTHUR_CG2_QUALIFICATION_RUN_DIR").unwrap());
    let authority = spending::standing_location();
    assert!(root.starts_with(&authority) && root != authority);
    let revision = std::env::var("ARTHUR_CG2_REVISION").expect("committed revision");
    assert!(revision.len() == 40 && revision.bytes().all(|b| b.is_ascii_hexdigit()));
    new_run_directory(APPROVAL, &root).expect("fresh private run directory");
    let plan = selected_plan(&root, &archive, &cfg, &selected);
    let key_file = PathBuf::from(std::env::var_os("ARTHUR_P6A_ENV_FILE").unwrap());
    let (key, _) = dotenv(&key_file).expect("private provider credentials");
    let material = material(&cfg);
    let budget = Budget::standing(&root, root.to_str().unwrap(), &material, RUN_LIMIT, worst)
        .expect("standing ledger admission denied; no paid dispatch");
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
    wire.log(
        json!({"state":"started","ceiling_microusd":RUN_LIMIT,"input_cap":INPUT_CAP,
        "worst_case_microusd":worst,"policy":verification::POLICY,"revision":revision,
        "material":material,"cases":selected}),
    );
    let judge = Judge {
        wire: &wire,
        descriptor: cfg.verification.clone(),
        qualified: AtomicBool::new(false),
        first: Mutex::new(None),
    };
    let reasoner = Reasoner {
        wire: &wire,
        descriptor: cfg.s2.clone(),
    };
    let data = cases();
    run(async {
        for f in plan {
            if let Some(reason) = budget.stop_reason() {
                wire.log(json!({"state":"stopped","before_case":f.id,"reason":reason}));
                return;
            }
            budget.scope(f.id, None);
            wire.log(
                json!({"state":"case_started","case":f.id,"expected":f.expected,
                "proposal":f.proposed}),
            );
            let lab = Lab {
                store: CaptureStore::open(&root.join(format!("{}.sqlite", f.id))).unwrap(),
            };
            if FRESH.contains(&f.id) {
                let case = data.iter().find(|case| case.id == f.id).unwrap();
                let prior = f.prior.filter(|_| f.id == "17");
                reason_case(&wire, &judge, &reasoner, &lab, case, f.input, prior).await;
            } else if let Some(id) = &f.run {
                let report = lab.store.semantic_report(id).unwrap();
                let observation = report
                    .observations
                    .iter()
                    .find(|o| o.input.pair.id == f.input.pair.id)
                    .unwrap();
                verify_case(&wire, &judge, &lab, f.id, id, observation).await;
            }
        }
        wire.log(json!({"state":"finished","budget_stop":budget.stop_reason()}));
    });
}
