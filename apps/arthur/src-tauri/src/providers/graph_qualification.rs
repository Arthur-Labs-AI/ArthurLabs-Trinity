//! One-shot v3 qualification of the reviewed cases, isolated from application inference.
use super::*;
use crate::providers::graph_smoke::semantic_contract_tests::{
    answer, input as contrast_input, CONTRASTS,
};

const MAX_SPEND: u64 = 800_000;
const CASE_NAMES: [&str; 6] = [
    "en-extends",
    "bg-extends",
    "en-supports",
    "bg-supports",
    "en-ambiguous",
    "bg-ambiguous",
];
const SAVED: [&str; 3] = ["17", "26", "41"];
const SAVED_EVENTS: &str = "4f2c2eb699c1f07ae197670774768233c689815672d6907dd9f97c06fd32cfc3";

fn schedule_bound(cfg: &Config) -> u128 {
    let cap = |d: &Descriptor| estimated_cost(d, INPUT_CAP, d.max_output_tokens.into());
    (CASE_NAMES.len() + SAVED.len()) as u128 * cap(&cfg.verification) + cap(&cfg.s2)
}

struct Focal {
    id: &'static str,
    input: Input,
    run: Option<String>,
    proposed: Option<Label>,
    expected: Option<Label>,
    prior: Option<classification::Semantic>,
}

struct FixtureProposal<'a>(&'a Descriptor, Label);
impl Provider for FixtureProposal<'_> {
    fn descriptor(&self) -> &Descriptor {
        self.0
    }

    fn classify<'a>(
        &'a self,
        req: &'a classification::Request,
    ) -> crate::async_util::BoxFuture<'a, Result<Completion, ProviderFailure>> {
        Box::pin(async {
            assert_eq!(req.stage, Stage::Two);
            assert_eq!(req.inputs.len(), 1);
            let bytes =
                serde_json::to_vec(&json!({"answers":[answer(&req.inputs[0], self.1)]})).unwrap();
            Ok(Completion {
                bytes,
                reported_model: self.0.revision.clone().unwrap(),
                input_tokens: Some(0),
                output_tokens: Some(0),
            })
        })
    }
}

fn contrast(root: &Path, index: usize, cfg: &Config) -> Focal {
    let id = CASE_NAMES[index];
    let (a, b, kind, _) = CONTRASTS[index];
    fixture(
        root,
        id,
        a,
        b,
        kind,
        (index < 4).then_some(Label::Relation {
            kind,
            direction: Direction::AToB,
        }),
        cfg,
    )
}

fn fixture(
    root: &Path,
    id: &'static str,
    a: (&str, &str),
    b: (&str, &str),
    kind: RelationKind,
    expected: Option<Label>,
    cfg: &Config,
) -> Focal {
    let lab = Lab {
        store: CaptureStore::open(&root.join(format!("{id}.sqlite"))).unwrap(),
    };
    let identity = OPTIONS[0].identity("2026-11-19T00:00:00Z".into());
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

    let template = contrast_input(a, b);
    let ids: Vec<_> = [&template.a, &template.b]
        .into_iter()
        .enumerate()
        .map(|(index, side)| {
            let id = lab.object(
                &project,
                "idea",
                ["Contrast A", "Contrast B"][index],
                &side.snapshot.body,
            );
            let source = lab.store.graph_claim_source(&project, &id).unwrap();
            let mut extraction = side.extraction.clone();
            extraction.key = source.snapshot().key.clone();
            lab.store
                .save_graph_claims(&source, "cg2.fixture.semantic.3", extraction)
                .unwrap();
            id
        })
        .collect();
    let stop = AtomicBool::new(false);
    let found = lab
        .store
        .discover_graph_candidates(&project, &ids[0], &Default::default(), &stop)
        .unwrap();
    let mut inputs = lab
        .store
        .classification_inputs(&found, BENCHMARK_POLICY)
        .unwrap();
    assert_eq!(inputs.len(), 1, "one synthetic pair for {id}");
    let input = inputs.remove(0);
    assert_eq!(input.a.snapshot.body, a.0);
    assert_eq!(input.b.snapshot.body, b.0);
    let proposed = Label::Relation {
        kind,
        direction: Direction::AToB,
    };
    let one = SavedOne {
        descriptor: graph_drex::descriptor(),
        judgement: None,
    };
    let two = FixtureProposal(&cfg.s2, proposed);
    let policy = policy(Arm::B, None, false);
    let run_id = lab
        .store
        .begin_semantic_run(
            &format!("quality/final/{id}"),
            &project,
            std::slice::from_ref(&input),
            input.coverage.clone(),
            &policy,
            one.descriptor(),
            two.descriptor(),
        )
        .unwrap();
    let report = run(execute_stages(
        &lab.store,
        &run_id,
        &one,
        &two,
        &stop,
        &[Stage::Two],
    ))
    .unwrap();
    assert_eq!(
        label(report.observations[0].effective.as_ref()),
        Some(proposed)
    );
    Focal {
        id,
        input,
        run: Some(run_id),
        proposed: Some(proposed),
        expected,
        prior: None,
    }
}

fn prepared(root: &Path, archive: &Path, cfg: &Config) -> Vec<Focal> {
    let mut plan = (0..CASE_NAMES.len())
        .map(|index| contrast(root, index, cfg))
        .collect::<Vec<_>>();
    plan.extend(saved_cases(root, archive, cfg, &SAVED));
    check_grants(root, &plan);
    plan
}

fn saved_cases(root: &Path, archive: &Path, cfg: &Config, ids: &[&'static str]) -> Vec<Focal> {
    let original = fs::read(archive.join("events.jsonl")).unwrap();
    assert_eq!(crate::graph_v2::benchmark::digest(&original), SAVED_EVENTS);
    let events = std::str::from_utf8(&original)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .collect::<Vec<_>>();
    let data = cases();
    let mut plan = Vec::with_capacity(ids.len());
    for &id in ids {
        let case = data.iter().find(|case| case.id == id).unwrap();
        let file = format!("{id}.sqlite");
        assert!(!archive.join(format!("{file}-wal")).exists());
        let clone = root.join(&file);
        fs::copy(archive.join(&file), &clone).expect("copy validated synthetic project");
        let lab = Lab {
            store: CaptureStore::open(&clone).unwrap(),
        };
        let (project, snapshots) = sources(&lab.store, case);
        let staging_name = if id == "17" {
            "classification_result"
        } else {
            "decision"
        };
        let event = events
            .iter()
            .find(|event| event["state"] == staging_name && event["case"] == id)
            .unwrap();
        let (observation, run_id) = if id == "17" {
            (event["observation"].clone(), None)
        } else {
            (
                event["edge"]["observation"].clone(),
                Some(event["edge"]["run"].as_str().unwrap().to_owned()),
            )
        };
        let observation: Observation = serde_json::from_value(observation).unwrap();
        let input = observation.input;
        input.validate().unwrap();
        for (current, archived) in snapshots.iter().zip([&input.a, &input.b]) {
            assert_eq!(fingerprint(current), fingerprint(&archived.snapshot));
            let saved = lab
                .store
                .current_graph_claims(&project, &current.key.object.0)
                .unwrap()
                .unwrap();
            assert_eq!(fingerprint(&saved.extraction), archived.publication);
        }
        if let Some(run_id) = &run_id {
            let manifest = lab.store.semantic_manifest(run_id).unwrap();
            assert_eq!(manifest.policy.max_retries, 0);
            assert_eq!(manifest.two, cfg.s2);
            let report = lab.store.semantic_report(run_id).unwrap();
            assert_eq!(report.observations[0].input.pair.id, input.pair.id);
        }
        plan.push(Focal {
            id,
            input,
            run: run_id,
            proposed: label(observation.effective.as_ref()),
            expected: Some(case.gold(0, 0)),
            prior: observation.one,
        });
    }

    plan
}

fn check_grants(root: &Path, plan: &[Focal]) {
    // Check each isolated grant before any paid request. Native semantics and
    // the writer also recheck relevant permission generations at dispatch.
    for focal in plan {
        let conn = rusqlite::Connection::open_with_flags(
            root.join(format!("{}.sqlite", focal.id)),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .unwrap();
        let project = &focal.input.a.snapshot.key.project.0;
        assert!(conn.query_row::<bool,_,_>(
            "SELECT EXISTS(SELECT 1 FROM cg2_verification_permissions WHERE project_id=?1 AND provider='openai' AND enabled=1)",
            [project],|row|row.get(0)).unwrap());
        assert!(conn.query_row::<bool,_,_>(
            "SELECT EXISTS(SELECT 1 FROM cg2_semantic_permissions WHERE project_id=?1 AND provider='openai' AND stage='two' AND enabled=1)",
            [project],|row|row.get(0)).unwrap());
    }
}

#[test]
#[ignore = "offline dry-run of the nine isolated fixture and archive stores"]
fn qualification_prepares_all_nine_authoritative_inputs() {
    let root = tempfile::tempdir().unwrap();
    let archive = PathBuf::from(std::env::var_os("ARTHUR_CG2_QUALIFICATION_ARCHIVE").unwrap());
    let cfg = config();
    Budget::validate_config(&cfg);
    assert_eq!(schedule_bound(&cfg), 774_144);
    let plan = prepared(root.path(), &archive, &cfg);
    assert_eq!(plan.len(), 9);
    assert_eq!(plan.iter().filter(|focal| focal.run.is_none()).count(), 1);
}

#[test]
#[ignore = "separately authorized one-shot $0.80 live semantic qualification"]
fn p6a_final_semantic_qualification() {
    assert_eq!(verification::POLICY, "cg2.evidence.3");
    assert_eq!(
        std::env::var("ARTHUR_CG2_QUALIFICATION_APPROVAL").as_deref(),
        Ok("cg2-final-semantic-once-80-cents")
    );
    let cfg = config();
    Budget::validate_config(&cfg);
    assert_eq!(schedule_bound(&cfg), 774_144);
    assert!(schedule_bound(&cfg) <= u128::from(MAX_SPEND));
    let archive = PathBuf::from(std::env::var_os("ARTHUR_CG2_QUALIFICATION_ARCHIVE").unwrap());
    let root = PathBuf::from(std::env::var_os("ARTHUR_CG2_QUALIFICATION_RUN_DIR").unwrap());
    new_run_directory(APPROVAL, &root).expect("fresh private run directory");
    let plan = prepared(&root, &archive, &cfg);
    let budget = Budget::with_ceiling(&root, MAX_SPEND);
    let env = PathBuf::from(std::env::var_os("ARTHUR_P6A_ENV_FILE").unwrap());
    let (key, _) = dotenv(&env).expect("private provider credentials");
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
    wire.log(json!({"state":"started","ceiling_microusd":MAX_SPEND,"request_input_cap":INPUT_CAP,
        "worst_case_microusd":schedule_bound(&cfg),"repository_base":"73e14e1","policy":verification::POLICY,
        "cases":plan.iter().map(|focal| focal.id).collect::<Vec<_>>()}));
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
        for focal in plan {
            if let Some(reason) = budget.stop_reason() {
                wire.log(json!({"state":"stopped","before_case":focal.id,"reason":reason}));
                return;
            }
            budget.scope(focal.id, None);
            wire.log(
                json!({"state":"case_started","case":focal.id,"expected":focal.expected,
                "expected_ambiguous":focal.expected.is_none(),"proposal":focal.proposed}),
            );
            let lab = Lab {
                store: CaptureStore::open(&root.join(format!("{}.sqlite", focal.id))).unwrap(),
            };
            if let Some(run_id) = &focal.run {
                let report = lab.store.semantic_report(run_id).unwrap();
                let observation = report
                    .observations
                    .iter()
                    .find(|o| o.input.pair.id == focal.input.pair.id)
                    .unwrap();
                verify_case(&wire, &judge, &lab, focal.id, run_id, observation).await;
            } else {
                let case = data.iter().find(|case| case.id == focal.id).unwrap();
                reason_case(
                    &wire,
                    &judge,
                    &reasoner,
                    &lab,
                    case,
                    focal.input,
                    focal.prior,
                )
                .await;
            }
        }
        wire.log(json!({"state":"finished","budget_stop":budget.stop_reason()}));
    });
}

#[test]
#[ignore = "same qualification, complete only the undispatched case 17"]
fn p6a_complete_undispatched_dependency_case() {
    assert_eq!(verification::POLICY, "cg2.evidence.3");
    assert_eq!(
        std::env::var("ARTHUR_CG2_QUALIFICATION_APPROVAL").as_deref(),
        Ok("cg2-final-semantic-once-80-cents")
    );
    let root = PathBuf::from(std::env::var_os("ARTHUR_CG2_QUALIFICATION_RUN_DIR").unwrap());
    let saved = fs::read(root.join("events.jsonl")).unwrap();
    let events: Vec<Value> = std::str::from_utf8(&saved)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(events[0]["state"], "started");
    assert_eq!(events[0]["ceiling_microusd"], MAX_SPEND);
    assert_eq!(events.last().unwrap()["state"], "finished");
    assert_eq!(
        events
            .iter()
            .filter(|event| event["state"] == "decision")
            .count(),
        9
    );
    let inherited = events
        .iter()
        .find(|event| event["state"] == "classification_result" && event["case"] == "17")
        .unwrap();
    let observation: Observation =
        serde_json::from_value(inherited["observation"].clone()).unwrap();
    let input = observation.input;
    input.validate().unwrap();
    let prior = observation.one.expect("saved Drex verdict");
    let cfg = config();
    Budget::validate_config(&cfg);
    assert_eq!(schedule_bound(&cfg), 774_144);
    let previous_verifier = events
        .iter()
        .find(|event| event["state"] == "decision" && event["case"] == "en-extends")
        .unwrap();
    assert_eq!(previous_verifier["edge"]["policy"], verification::POLICY);
    assert_eq!(
        previous_verifier["edge"]["assessment"]["reason"],
        "grounded"
    );
    assert_eq!(
        previous_verifier["edge"]["verifier"],
        serde_json::to_value(&cfg.verification).unwrap()
    );
    let reserved: Vec<Value> = fs::read_to_string(root.join("spend.jsonl"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter(|event| event["state"] == "reserved")
        .collect();
    assert_eq!(reserved.len(), 8);
    assert!(reserved
        .iter()
        .all(|event| event["stage"] == "verification" && event["case"] != "17"));

    let marker = root.join("continue-17");
    OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(marker)
        .unwrap()
        .sync_all()
        .unwrap();
    File::open(&root).unwrap().sync_all().unwrap();
    let budget = Budget::resume_settled(&root, MAX_SPEND);
    let ceiling_cost = |d: &Descriptor| estimated_cost(d, INPUT_CAP, d.max_output_tokens.into());
    assert!(
        u128::from(budget.remaining()) >= ceiling_cost(&cfg.s2) + ceiling_cost(&cfg.verification)
    );
    let lab = Lab {
        store: CaptureStore::open(&root.join("17.sqlite")).unwrap(),
    };
    let data = cases();
    let case = data.iter().find(|case| case.id == "17").unwrap();
    let (_, snapshots) = sources(&lab.store, case);
    assert_eq!(fingerprint(&snapshots[0]), fingerprint(&input.a.snapshot));
    assert_eq!(fingerprint(&snapshots[1]), fingerprint(&input.b.snapshot));

    let env = PathBuf::from(std::env::var_os("ARTHUR_P6A_ENV_FILE").unwrap());
    let (key, _) = dotenv(&env).expect("private provider credentials");
    let events = Journal(
        OpenOptions::new()
            .append(true)
            .open(root.join("events.jsonl"))
            .unwrap(),
    );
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
        diagnostics: Mutex::new(events),
    };
    wire.log(
        json!({"state":"continue_undispatched","case":"17","remaining_microusd":budget.remaining(),
        "replaces":"replayed S2 result; no prior paid dispatch in this case"}),
    );
    budget.scope("17", None);
    let judge = Judge {
        wire: &wire,
        descriptor: cfg.verification.clone(),
        qualified: AtomicBool::new(true),
        first: Mutex::new(None),
    };
    let reasoner = Reasoner {
        wire: &wire,
        descriptor: cfg.s2.clone(),
    };
    run(reason_case(
        &wire,
        &judge,
        &reasoner,
        &lab,
        case,
        input,
        Some(prior),
    ));
    wire.log(json!({"state":"finished","budget_stop":budget.stop_reason()}));
}

#[path = "graph_standing_qualification.rs"]
mod standing_qualification;
