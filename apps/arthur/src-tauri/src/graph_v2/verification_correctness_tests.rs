use super::*;
use crate::graph_v2::{
    claims::{Field, Span},
    proposition_contract::{FocusEndpoint, FocusProof, PropositionRole},
};
use serde_json::{json, Value};
fn records() -> Vec<Value> {
    serde_json::from_slice(&std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/architecture/cognitive-graph-v2/incremental-live-2026-11-23/graph.json")).unwrap()).unwrap_or_else(|_| {
        let v:Value=serde_json::from_slice(&std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/architecture/cognitive-graph-v2/incremental-live-2026-11-23/graph.json")).unwrap()).unwrap();
        serde_json::from_value(v["relations"].clone()).unwrap()
    })
}
fn exact(source: &super::super::classification::ClaimSource, quote: &str) -> Span {
    let start = source.snapshot.body.find(quote).unwrap();
    Span {
        field: Field::Body,
        start_utf8: start,
        end_utf8: start + quote.len(),
        quote: quote.into(),
    }
}
fn focused(
    r: &Value,
    a_text: &str,
    b_text: &str,
    a_role: PropositionRole,
    b_role: PropositionRole,
) -> FocusProof {
    let o: Observation = serde_json::from_value(r["observation"].clone()).unwrap();
    let displacement = if r["kind"] == "supersedes" {
        let source = if r["direction"] == "a_to_b" {
            &o.input.a
        } else {
            &o.input.b
        };
        Some(exact(
            source,
            source.snapshot.body.split(". ").next().unwrap(),
        ))
    } else {
        None
    };
    FocusProof {
        a: FocusEndpoint {
            predicate: exact(&o.input.a, a_text),
            role: a_role,
        },
        b: FocusEndpoint {
            predicate: exact(&o.input.b, b_text),
            role: b_role,
        },
        same_action: Finding::Satisfied,
        compatible_scope: Finding::Satisfied,
        compatible_conditions: Finding::Satisfied,
        compatible_time: Finding::Satisfied,
        displacement,
    }
}
#[test]
fn graph_correctness_replays_all_76_saved_positive_records_without_dispatch() {
    let rows = records();
    assert_eq!(rows.len(), 76);
    let mut results = Vec::new();
    let (mut before, mut after, mut deferred) = (0, 0, 0);
    for r in rows {
        if r["assessment"].is_null() {
            deferred += 1;
            results.push(json!({"id":r["id"],"old_reason":r["reason"],"new_reason":"no_saved_assessment","status_preserved":r["status"]}));
            continue;
        }
        let answer: Assessment = serde_json::from_value(r["assessment"].clone()).unwrap();
        let mut req = Request {
            attempt: answer.attempt.clone(),
            policy: "cg2.evidence.10.muse-diagnostic.1",
            rubric: rubric(answer.kind),
            observation: serde_json::from_value(r["observation"].clone()).unwrap(),
        };
        let bytes = serde_json::to_vec(&answer).unwrap();
        let old = assess(&req, &bytes);
        req.policy = MUSE_DIAGNOSTIC_POLICY;
        let new = assess(&req, &bytes);
        if old
            .as_ref()
            .is_ok_and(|(_, a)| a.reason == Reason::Grounded)
        {
            before += 1;
        }
        if new
            .as_ref()
            .is_ok_and(|(_, a)| a.reason == Reason::Grounded)
        {
            after += 1;
        }
        let describe = |v: &Result<(Status, Assessment), Reason>| match v {
            Ok((s, a)) => json!({"admission":s,"reason":a.reason}),
            Err(e) => json!({"error":e}),
        };
        // A stricter endpoint gate must not create a new positive acceptance.
        if new
            .as_ref()
            .is_ok_and(|(_, a)| a.reason == Reason::Grounded)
        {
            assert!(old
                .as_ref()
                .is_ok_and(|(_, a)| a.reason == Reason::Grounded));
        }
        results.push(json!({"id":r["id"],"kind":r["kind"],"old":describe(&old),"new":describe(&new),"diagnostics":proof_diagnostics(&req.observation,Some(&answer),req.policy)}));
    }
    assert_eq!((before, after, deferred), (13, 7, 5));
    if let Ok(path) = std::env::var("ARTHUR_CORRECTNESS_REPLAY_OUTPUT") {
        std::fs::write(path,serde_json::to_vec_pretty(&json!({"records":76,"saved_assessments":71,"deferred_without_assessment":deferred,"grounded_before":before,"grounded_after":after,"results":results})).unwrap()).unwrap();
    }
}
#[test]
fn graph_correctness_actual_endpoint_facts_do_not_displace_the_old_routing_rule() {
    use PropositionRole::*;
    let cases=[("492888265367","queue","отваря",Proposition,Proposition,false),
        ("7d9813975e64","applies","отваря",ScopeOnly,Proposition,false),
        ("5829d38792a8","applies","важи",ScopeOnly,ScopeOnly,false),
        ("981955dbd614","gave us a uniform baseline","са първи",Explanation,GoverningRule,false),
        ("a88ca3dd1333","се използва","made small formatting changes cost as much to initiate as changes to the release logic",GoverningRule,Observation,false),
        ("7f50d3ba79ce","са първи","sent every code review through the larger cloud model",GoverningRule,GoverningRule,true)];
    for (id, a, b, ar, br, accept) in cases {
        let rows = records();
        let r = rows
            .iter()
            .find(|r| r["id"].as_str().unwrap().starts_with(id))
            .unwrap();
        let mut answer: Assessment = serde_json::from_value(r["assessment"].clone()).unwrap();
        answer.proof.as_mut().unwrap().focus = Some(focused(r, a, b, ar, br));
        let req = Request {
            attempt: answer.attempt.clone(),
            policy: MUSE_DIAGNOSTIC_POLICY,
            rubric: rubric(answer.kind),
            observation: serde_json::from_value(r["observation"].clone()).unwrap(),
        };
        let (_, answer) = assess(&req, &serde_json::to_vec(&answer).unwrap()).unwrap();
        assert_eq!(
            answer.reason == Reason::Grounded,
            accept,
            "{id}: {:?}",
            answer.reason
        );
    }
}
#[test]
fn graph_correctness_held_out_contradictions_require_selected_action_object_and_scope() {
    use crate::graph_v2::{
        claims::{Modality, Polarity},
        proposition_contract::diagnostics,
    };
    let row = records()
        .into_iter()
        .find(|r| r["kind"] == "contradicts" && r["reason"] == "grounded")
        .unwrap();
    let mut o: Observation = serde_json::from_value(row["observation"].clone()).unwrap();
    let mut input = o.input.clone();
    for (source, body, polarity, modality) in [
        (
            &mut input.a,
            "Service must encrypt archives.",
            Polarity::Positive,
            Modality::Requirement,
        ),
        (
            &mut input.b,
            "Service must not encrypt archives.",
            Polarity::Negative,
            Modality::Prohibition,
        ),
    ] {
        source.snapshot.body = body.into();
        source.claim.subject = "Service".into();
        source.claim.predicate = "encrypt".into();
        source.claim.value = Some("archives".into());
        source.claim.polarity = polarity;
        source.claim.modality = modality;
        source.claim.anchors = vec![exact(source, body)];
    }
    let mut proof = FocusProof {
        a: FocusEndpoint {
            predicate: exact(&input.a, "encrypt archives"),
            role: PropositionRole::GoverningRule,
        },
        b: FocusEndpoint {
            predicate: exact(&input.b, "encrypt archives"),
            role: PropositionRole::GoverningRule,
        },
        same_action: Finding::Satisfied,
        compatible_scope: Finding::Satisfied,
        compatible_conditions: Finding::Satisfied,
        compatible_time: Finding::Satisfied,
        displacement: None,
    };
    let check = |i: &crate::graph_v2::classification::Input, p: &FocusProof| {
        diagnostics(i, RelationKind::Contradicts, Direction::Symmetric, Some(p))
    };
    assert!(check(&input, &proof).is_empty());
    let mut answer: Assessment = serde_json::from_value(row["assessment"].clone()).unwrap();
    answer.evidence = [&input.a, &input.b]
        .into_iter()
        .map(|source| crate::graph_v2::decision::Evidence {
            claim: source.claim.id.clone(),
            span: source.claim.anchors[0].clone(),
            role: crate::graph_v2::decision::EvidenceRole::Assertion,
        })
        .collect();
    let mut semantic = crate::graph_v2::semantic_contract::SemanticProof::fixture(
        &input,
        RelationKind::Contradicts,
        Direction::Symmetric,
        &answer.evidence,
    );
    semantic.focus = Some(proof.clone());
    semantic.subject = crate::graph_v2::semantic_contract::SubjectLink::SameReferent;
    answer.proof = Some(semantic);
    o.input = input.clone();
    assert!(semantic_contract_holds(
        &o,
        &answer,
        RelationKind::Contradicts,
        Direction::Symmetric,
        MUSE_DIAGNOSTIC_POLICY
    ));
    let full_assertion = answer.evidence[0].span.clone();
    answer.evidence[0].span = exact(&input.a, "Service");
    assert!(!semantic_contract_holds(
        &o,
        &answer,
        RelationKind::Contradicts,
        Direction::Symmetric,
        MUSE_DIAGNOSTIC_POLICY
    ));
    answer.evidence[0].span = full_assertion;
    answer.proof.as_mut().unwrap().subject =
        crate::graph_v2::semantic_contract::SubjectLink::ExplicitlyLinked;
    assert!(!semantic_contract_holds(
        &o,
        &answer,
        RelationKind::Contradicts,
        Direction::Symmetric,
        MUSE_DIAGNOSTIC_POLICY
    ));

    proof.compatible_time = Finding::Failed;
    assert!(!check(&input, &proof).is_empty());
    proof.compatible_time = Finding::Satisfied;
    // A model cannot select a different action from a larger compound anchor.
    input.a.snapshot.body = "Service must open archives and queue a transfer.".into();
    input.a.claim.anchors = vec![exact(&input.a, &input.a.snapshot.body)];
    input.a.claim.predicate = "queue".into();
    proof.a.predicate = exact(&input.a, "open archives");
    assert!(check(&input, &proof).contains(&"selected_predicate_not_source_bound"));
    input.a.claim.predicate = "open".into();
    assert!(check(&input, &proof).contains(&"contradiction_action_identity_not_established"));
    proof.a.predicate.field = Field::Title;
    assert!(check(&input, &proof).contains(&"selected_predicate_not_source_bound"));
    proof.a.role = PropositionRole::ScopeOnly;
    assert!(check(&input, &proof).contains(&"contradiction_endpoint_not_proposition"));
}

#[test]
fn graph_correctness_heldout_supersession_requires_rules_and_exact_lineage() {
    use crate::graph_v2::{claims::Modality, proposition_contract::diagnostics};
    let row = records()
        .into_iter()
        .find(|r| r["id"].as_str().unwrap().starts_with("7f50d3ba79ce"))
        .unwrap();
    let o: Observation = serde_json::from_value(row["observation"].clone()).unwrap();
    let mut input = o.input;
    input.a.snapshot.body =
        "November policy replaces April policy. Exports must use signed manifests.".into();
    input.b.snapshot.body = "April policy requires encrypted manifests.".into();
    for (side, predicate) in [(&mut input.a, "use"), (&mut input.b, "requires")] {
        side.claim.predicate = predicate.into();
        side.claim.value = Some(
            if predicate == "use" {
                "signed manifests"
            } else {
                "encrypted manifests"
            }
            .into(),
        );
        side.claim.modality = Modality::Requirement;
        side.claim.anchors = vec![exact(side, &side.snapshot.body)];
        side.claim.quantifiers.clear();
    }
    let mut proof = FocusProof {
        a: FocusEndpoint {
            predicate: exact(&input.a, "use signed manifests"),
            role: PropositionRole::GoverningRule,
        },
        b: FocusEndpoint {
            predicate: exact(&input.b, "requires encrypted manifests"),
            role: PropositionRole::GoverningRule,
        },
        same_action: Finding::Uncertain,
        compatible_scope: Finding::Satisfied,
        compatible_conditions: Finding::Satisfied,
        compatible_time: Finding::Satisfied,
        displacement: Some(exact(&input.a, "November policy replaces April policy.")),
    };
    let check = |i: &crate::graph_v2::classification::Input, p: &FocusProof, d| {
        diagnostics(i, RelationKind::Supersedes, d, Some(p))
    };
    assert!(check(&input, &proof, Direction::AToB).is_empty());
    assert!(!check(&input, &proof, Direction::BToA).is_empty());
    proof.displacement = None;
    assert!(
        check(&input, &proof, Direction::AToB).contains(&"explicit_displacement_not_source_bound")
    );
    proof.displacement = Some(exact(&input.a, "November policy replaces April policy."));
    input.b.snapshot.body = "The old policy reduced network costs.".into();
    input.b.claim.predicate = "reduced".into();
    input.b.claim.value = Some("network costs".into());
    input.b.claim.modality = Modality::Fact;
    input.b.claim.anchors = vec![exact(&input.b, &input.b.snapshot.body)];
    proof.b.predicate = exact(&input.b, "reduced network costs");
    // Even a falsely supplied GoverningRule role cannot promote this plain
    // historical effect into the displaced rule.
    assert!(check(&input, &proof, Direction::AToB)
        .contains(&"supersession_endpoint_not_governing_rule"));
}

#[test]
fn graph_correctness_context_quantifier_cannot_make_an_effect_a_governing_rule() {
    use crate::graph_v2::{claims::Modality, proposition_contract::diagnostics};
    let row = records()
        .into_iter()
        .find(|r| r["id"].as_str().unwrap().starts_with("7f50d3ba79ce"))
        .unwrap();
    let mut p = focused(
        &row,
        "са първи",
        "sent every code review through the larger cloud model",
        PropositionRole::GoverningRule,
        PropositionRole::GoverningRule,
    );
    let o: Observation = serde_json::from_value(row["observation"].clone()).unwrap();
    let mut input = o.input;
    for (body, anchor) in [
        (
            "Every export used a signature. That reduced costs.",
            "That reduced costs.",
        ),
        (
            "Every export used a signature; that reduced costs.",
            "Every export used a signature; that reduced costs.",
        ),
    ] {
        input.b.snapshot.body = body.into();
        input.b.claim.predicate = "reduced".into();
        input.b.claim.subject = "That".into();
        input.b.claim.value = Some("costs".into());
        input.b.claim.modality = Modality::Fact;
        input.b.claim.anchors = vec![exact(&input.b, anchor)];
        input.b.claim.quantifiers = vec![exact(&input.b, "Every export")];
        p.b.predicate = exact(&input.b, "reduced costs");
        let d = diagnostics(&input, RelationKind::Supersedes, Direction::AToB, Some(&p));
        assert!(!d.contains(&"selected_predicate_not_source_bound"));
        assert!(d.contains(&"supersession_endpoint_not_governing_rule"));
        p.b.predicate = exact(&input.b, body);
        assert!(
            diagnostics(&input, RelationKind::Supersedes, Direction::AToB, Some(&p))
                .contains(&"selected_predicate_not_source_bound")
        );
    }
}

#[test]
#[ignore = "read-only qualification of explicitly supplied saved real-provider evidence"]
fn export_saved_native_evidence_qualification() {
    let input =
        std::env::var_os("ARTHUR_SAVED_EVIDENCE_INPUT").expect("saved relation rows required");
    let output = std::env::var_os("ARTHUR_SAVED_EVIDENCE_OUTPUT").expect("report path required");
    let rows: Vec<Value> = serde_json::from_slice(&std::fs::read(input).unwrap()).unwrap();
    let mut results = Vec::new();
    for row in rows {
        let r = row.get("payload").unwrap_or(&row);
        assert_eq!(r["policy"], MUSE_DIAGNOSTIC_POLICY);
        if r["assessment"].is_null() {
            results.push(
                json!({"id":r["id"],"persisted_reason":r["reason"],"saved_assessment":false}),
            );
            continue;
        }
        let answer: Assessment = serde_json::from_value(r["assessment"].clone()).unwrap();
        let request = Request {
            attempt: answer.attempt.clone(),
            policy: MUSE_DIAGNOSTIC_POLICY,
            rubric: rubric(answer.kind),
            observation: serde_json::from_value(r["observation"].clone()).unwrap(),
        };
        let (status, checked) = assess(&request, &serde_json::to_vec(&answer).unwrap()).unwrap();
        assert_eq!(serde_json::to_value(checked.reason).unwrap(), r["reason"]);
        results.push(json!({"id":r["id"],"persisted_reason":r["reason"],"saved_assessment":true,
            "native_status":status,"diagnostics":proof_diagnostics(&request.observation,Some(&answer),request.policy)}));
    }
    std::fs::write(output, serde_json::to_vec_pretty(&results).unwrap()).unwrap();
}
