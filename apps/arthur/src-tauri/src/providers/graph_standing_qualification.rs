//! The prepared six-case targeted qualification, with shared standing spend.
use super::*;

const RUN_LIMIT: u64 = 550_000;
const POS_EXT: &str = "bg-report-extension";
const POS_SUPPORT: &str = "bg-en-support";
const OVERLAP: &str = "en-ambiguous";
const ALL: [&str; 6] = [POS_EXT, POS_SUPPORT, OVERLAP, "17", "26", "41"];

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
    let ids = ["17", "26", "41"]
        .into_iter()
        .filter(|id| selected.iter().any(|value| value == id))
        .collect::<Vec<_>>();
    plan.extend(saved_cases(root, archive, cfg, &ids));
    check_grants(root, &plan);
    assert_eq!(plan.len(), selected.len());
    plan
}

fn schedule(cfg: &Config, selected: &[String]) -> u64 {
    let full = |d: &Descriptor| estimated_cost(d, INPUT_CAP, d.max_output_tokens.into()) as u64;
    selected.len() as u64 * full(&cfg.verification)
        + u64::from(selected.iter().any(|case| case == "17")) * full(&cfg.s2)
}

fn material(cfg: &Config) -> String {
    fingerprint(&(
        verifier_operation_key(cfg),
        classification::system_prompt(&Stage::Two),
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
    assert_eq!(schedule(&cfg, &selected), 528_384);
    let plan = selected_plan(root.path(), &archive, &cfg, &selected);
    assert_eq!(plan.len(), 6);
    assert_eq!(plan.iter().filter(|f| f.run.is_none()).count(), 1);
    for focal in &plan {
        let Some(id) = &focal.run else { continue };
        let store = CaptureStore::open(&root.path().join(format!("{}.sqlite", focal.id))).unwrap();
        let report = store.semantic_report(id).unwrap();
        let observation = report
            .observations
            .into_iter()
            .find(|o| o.input.pair.id == focal.input.pair.id)
            .unwrap();
        let (kind, _, _) = verification::proposal(&observation).unwrap();
        let request = verification::Request {
            attempt: "offline-admission".into(),
            policy: verification::POLICY,
            rubric: verification::rubric(kind),
            observation,
        };
        let body = verifier_wire::body(&cfg.verification, &request);
        assert!(
            check_body(&cfg.verification, &body).is_ok(),
            "P4 wire cap violated for {}, wire size {}",
            focal.id,
            serde_json::to_vec(&body).unwrap().len()
        );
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
            if let Some(id) = &f.run {
                let report = lab.store.semantic_report(id).unwrap();
                let observation = report
                    .observations
                    .iter()
                    .find(|o| o.input.pair.id == f.input.pair.id)
                    .unwrap();
                verify_case(&wire, &judge, &lab, f.id, id, observation).await;
            } else {
                let case = data.iter().find(|case| case.id == f.id).unwrap();
                reason_case(&wire, &judge, &reasoner, &lab, case, f.input, f.prior).await;
            }
        }
        wire.log(json!({"state":"finished","budget_stop":budget.stop_reason()}));
    });
}
