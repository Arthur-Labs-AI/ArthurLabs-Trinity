//! Labelled evaluation of the CGv2.5 Luna reasoner (`luna_eval_cases.json`).
//!
//! `luna_eval_cases_are_well_formed` runs with the normal suite and costs
//! nothing. `luna_labelled_eval` sends every case to Luna in both orientations
//! through the app's own reasoner, so it is ignored and only runs when the
//! owner approves the paid requests:
//!
//! ```text
//! ARTHUR_LUNA_EVAL_APPROVED=YES
//! ARTHUR_LUNA_EVAL_ROOT=<app data folder with ai/config.json and credentials>
//! ARTHUR_LUNA_EVAL_OUT=<new file for per-case JSON lines>
//! ARTHUR_LUNA_EVAL_ONLY=<optional id prefix, for example "sw-">
//! cargo test --lib luna_labelled_eval -- --ignored --nocapture
//! ```
use crate::graph_v2::app_usage::StepUsage;
use crate::graph_v2::reasoner::{self as rsn, Contract, Hint, Idea, Partner, Reasoner, Request};
use crate::providers::ai::AiService;
use crate::providers::ai_config::AiConfigStore;
use crate::providers::graph_app::AppReasoner;
use crate::providers::secrets::FileSecretStore;
use serde::Deserialize;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const CASES: &str = include_str!("luna_eval_cases.json");
const KINDS: [&str; 7] = [
    "duplicates",
    "extends",
    "depends_on",
    "contradicts",
    "derived_from",
    "supersedes",
    "supports",
];
const SYMMETRIC: [&str; 2] = ["duplicates", "contradicts"];

#[derive(Deserialize)]
struct Set {
    version: String,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    id: String,
    topic: String,
    gold: String,
    source: Option<String>,
    accept: Vec<String>,
    a: Text,
    b: Text,
}

#[derive(Deserialize)]
struct Text {
    title: String,
    body: String,
}

fn set() -> Set {
    serde_json::from_str(CASES).expect("luna_eval_cases.json parses")
}

fn idea(id: &str, side: &str, text: &Text) -> Idea {
    Idea {
        object: format!("{id}-{side}"),
        revision: format!("{id}-{side}@1"),
        title: text.title.clone(),
        body: text.body.clone(),
        segments: crate::graph_v2::segments::sentences(&text.body),
    }
}

/// `kind:source` answers that count as correct, source being `a`, `b` or `sym`.
fn correct(case: &Case) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    if case.gold != "none" {
        out.insert(format!(
            "{}:{}",
            case.gold,
            case.source.as_deref().unwrap_or("sym")
        ));
    }
    out.extend(case.accept.iter().cloned());
    out
}

#[test]
fn luna_eval_cases_are_well_formed() {
    let set = set();
    assert_eq!(set.version, "luna-eval.1");
    let mut ids = BTreeSet::new();
    let mut per_kind: BTreeMap<&str, usize> = BTreeMap::new();
    for c in &set.cases {
        assert!(ids.insert(c.id.as_str()), "duplicate id {}", c.id);
        assert!(!c.topic.is_empty(), "{}", c.id);
        assert!(
            c.gold == "none" || KINDS.contains(&c.gold.as_str()),
            "{} gold {}",
            c.id,
            c.gold
        );
        let symmetric = c.gold == "none" || SYMMETRIC.contains(&c.gold.as_str());
        assert_eq!(c.source.is_none(), symmetric, "{} source", c.id);
        if let Some(source) = &c.source {
            assert!(source == "a" || source == "b", "{} source {source}", c.id);
        }
        for alt in &c.accept {
            let (kind, source) = alt
                .split_once(':')
                .unwrap_or_else(|| panic!("{} accept {alt}", c.id));
            assert!(KINDS.contains(&kind), "{} accept {alt}", c.id);
            assert!(["a", "b", "sym"].contains(&source), "{} accept {alt}", c.id);
        }
        for (side, text) in [("a", &c.a), ("b", &c.b)] {
            assert!(!text.title.trim().is_empty(), "{} {side} title", c.id);
            assert!(
                !crate::graph_v2::segments::sentences(&text.body).is_empty(),
                "{} {side} body",
                c.id
            );
        }
        assert_ne!(c.a.body, c.b.body, "{} compares an idea with itself", c.id);
        *per_kind.entry(c.gold.as_str()).or_default() += 1;
    }
    // Every kind is measured, and a large share are hard negatives.
    for kind in KINDS {
        assert!(
            per_kind.get(kind).copied().unwrap_or(0) >= 2,
            "too few {kind} cases"
        );
    }
    assert!(per_kind["none"] * 4 >= set.cases.len(), "too few negatives");
}

struct Judged {
    /// Accepted relations as `kind:source`, source `a`, `b` or `sym`.
    answers: Vec<String>,
    /// Rejected relations as `kind:reason`.
    rejected: Vec<String>,
    error: Option<String>,
}

/// One reasoner answer, validated exactly as the app validates it.
async fn judge(
    reasoner: &AppReasoner,
    request: &Request,
    a_object: &str,
    input: &mut u64,
    output: &mut u64,
) -> Judged {
    let failed = |error: String| Judged {
        answers: vec![],
        rejected: vec![],
        error: Some(error),
    };
    let c = match reasoner.reason(request).await {
        Err(e) => return failed(format!("{:?}", e.reason)),
        Ok(c) => c,
    };
    *input += c.input_tokens.unwrap_or(0);
    *output += c.output_tokens.unwrap_or(0);
    let Some(o) = rsn::decode(&c.bytes)
        .ok()
        .and_then(|w| rsn::validate_with(Contract::V2, request, &w).ok())
    else {
        return failed("invalid_output".into());
    };
    let side = |object: &str| if object == a_object { "a" } else { "b" };
    Judged {
        answers: o
            .proposals
            .iter()
            .map(|p| {
                let kind = rsn::kind_name(p.kind);
                if p.symmetric {
                    format!("{kind}:sym")
                } else {
                    format!("{kind}:{}", side(&p.source.object))
                }
            })
            .collect(),
        rejected: o
            .rejections
            .iter()
            .map(|r| format!("{}:{}", r.kind.map(rsn::kind_name).unwrap_or("-"), r.reason))
            .collect(),
        error: None,
    }
}

#[derive(Default)]
struct Tally {
    hit: usize,
    total: usize,
}

#[test]
#[ignore = "owner-approved Luna evaluation; dispatches paid requests"]
fn luna_labelled_eval() {
    assert_eq!(
        std::env::var("ARTHUR_LUNA_EVAL_APPROVED").as_deref(),
        Ok("YES")
    );
    let root =
        std::path::PathBuf::from(std::env::var_os("ARTHUR_LUNA_EVAL_ROOT").expect("profile"));
    let out_path =
        std::path::PathBuf::from(std::env::var_os("ARTHUR_LUNA_EVAL_OUT").expect("output"));
    assert!(
        !out_path.exists(),
        "refusing to overwrite {}",
        out_path.display()
    );
    let only = std::env::var("ARTHUR_LUNA_EVAL_ONLY").unwrap_or_default();
    let set = set();
    let cases: Vec<&Case> = set
        .cases
        .iter()
        .filter(|c| c.id.starts_with(&only))
        .collect();
    let planned = (cases.len() * 2) as u32;
    // Each orientation may add one swapped second look and one retry (which
    // may itself take a second look).
    let request_cap = planned * 4;

    let ai = AiService::new(
        AiConfigStore::new(root.join("ai/config.json")),
        Arc::new(FileSecretStore::new(root.join("credentials"))),
        None,
    );
    let usage = Arc::new(StepUsage::new(2_000_000, request_cap));
    let reasoner = AppReasoner::luna_v2_for_qualification(&ai, usage, false).expect("OpenAI key");
    let version = reasoner.descriptor().capability_version.clone();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();

    let mut lines = String::new();
    let mut by_kind: BTreeMap<String, Tally> = BTreeMap::new();
    let (mut false_links, mut negatives, mut wrong_kind, mut failures) = (0, 0, 0, 0);
    let (mut input, mut output) = (0u64, 0u64);
    let mut both_orientations = 0;

    runtime.block_on(async {
        for case in &cases {
            let (a, b) = (idea(&case.id, "a", &case.a), idea(&case.id, "b", &case.b));
            let want = correct(case);
            let mut hits = 0;
            for (focus, partner) in [(&a, &b), (&b, &a)] {
                let mut request = Request {
                    id: uuid::Uuid::new_v4().to_string(),
                    focus: focus.clone(),
                    partners: vec![Partner {
                        idea: partner.clone(),
                        hints: vec![Hint {
                            focus_segment: 0,
                            partner_segment: 0,
                            drex: None,
                        }],
                        retry_feedback: vec![],
                    }],
                };
                // Like the app: a pair whose every relation was rejected is
                // asked once more with the distinct rejection reasons (up to 3).
                let mut retried = false;
                let Judged {
                    answers,
                    rejected,
                    error,
                } = loop {
                    let judged =
                        judge(&reasoner, &request, &a.object, &mut input, &mut output).await;
                    if retried || !judged.answers.is_empty() || judged.rejected.is_empty() {
                        break judged;
                    }
                    let mut reasons: Vec<String> = judged
                        .rejected
                        .iter()
                        .filter_map(|r| r.split_once(':').map(|(_, why)| why.to_string()))
                        .collect();
                    reasons.sort();
                    reasons.dedup();
                    reasons.truncate(3);
                    request.id = uuid::Uuid::new_v4().to_string();
                    request.partners[0].retry_feedback = reasons;
                    retried = true;
                };
                let verdict = if error.is_some() {
                    failures += 1;
                    "failed"
                } else if case.gold == "none" {
                    negatives += 1;
                    if answers.is_empty() {
                        "correct"
                    } else {
                        false_links += 1;
                        "false_link"
                    }
                } else {
                    let tally = by_kind.entry(case.gold.clone()).or_default();
                    tally.total += 1;
                    if answers.iter().any(|a| want.contains(a)) {
                        tally.hit += 1;
                        hits += 1;
                        "found"
                    } else if answers.is_empty() {
                        "missed"
                    } else {
                        wrong_kind += 1;
                        "wrong_kind"
                    }
                };
                let line = json!({"id": case.id, "topic": case.topic, "gold": case.gold,
                    "focus": if focus.object == a.object { "a" } else { "b" }, "verdict": verdict,
                    "answers": answers, "rejected": rejected, "retried": retried,
                    "error": error, "version": version});
                println!("{line}");
                lines.push_str(&line.to_string());
                lines.push('\n');
            }
            if hits == 2 {
                both_orientations += 1;
            }
        }
    });
    std::fs::write(&out_path, lines).unwrap();

    let found: usize = by_kind.values().map(|t| t.hit).sum();
    let positives: usize = by_kind.values().map(|t| t.total).sum();
    println!(
        "\nLUNA EVAL {version} on {} cases ({} requests)",
        cases.len(),
        planned
    );
    for (kind, t) in &by_kind {
        println!("  {kind:13} found {}/{}", t.hit, t.total);
    }
    println!("  real links found  {found}/{positives}");
    println!(
        "  found from both sides  {both_orientations}/{}",
        cases.iter().filter(|c| c.gold != "none").count()
    );
    println!("  wrong kind        {wrong_kind}");
    println!("  false links       {false_links}/{negatives}");
    println!("  failed requests   {failures}");
    println!("  tokens            {input} in, {output} out");
}
