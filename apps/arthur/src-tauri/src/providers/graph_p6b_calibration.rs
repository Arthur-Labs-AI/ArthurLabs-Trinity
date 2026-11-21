//! Offline fitting and one-shot validation on independently reviewed development data.
use super::*;
use crate::graph_v2::decision::EscalationReason;
use crate::graph_v2::drex_calibration::{
    DrexCalibration, Validation, LANGUAGES, MIN_FIT, MIN_VALIDATION_PER_LANGUAGE, VERSION,
};

const DATASET: &str = "cg2.drex-reviewed-development.1";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cohort {
    schema_version: String,
    split: String,
    descriptor: String,
    operation: String,
    reviewers: [String; 2],
    adjudication: String,
    review_sha256: String,
    rows: Vec<Row>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    id: String,
    family: String,
    language: String,
    tags: BTreeSet<String>,
    #[serde(deserialize_with = "classification::required_nullable")]
    reference: Option<Label>,
    observation: Observation,
}

impl Cohort {
    fn read(
        bytes: &[u8],
        split: &str,
        descriptor: &Descriptor,
        policy: &Policy,
    ) -> Result<Self, &'static str> {
        let cohort: Self =
            serde_json::from_slice(bytes).map_err(|_| "invalid reviewed development cohort")?;
        if cohort.schema_version != DATASET
            || cohort.split != split
            || cohort.descriptor != descriptor.key()
            || cohort.operation != drex_calibration::binding()
            || !drex_calibration::sha256(&cohort.review_sha256)
            || cohort.reviewers[0].trim() == cohort.reviewers[1].trim()
            || cohort.reviewers.iter().any(|r| r.trim().is_empty())
            || cohort.adjudication.trim().is_empty()
        {
            return Err("development review attestation or Drex operation binding is invalid");
        }
        let mut ids = BTreeSet::new();
        let mut families = BTreeSet::new();
        let mut sources = BTreeSet::new();
        let mut candidates = BTreeSet::new();
        for row in &cohort.rows {
            let input = &row.observation.input;
            if !id(&row.id)
                || !id(&row.family)
                || !ids.insert(&row.id)
                || !families.insert(&row.family)
                || !candidates.insert(&input.pair.id)
                || !LANGUAGES.contains(&row.language.as_str())
                || input.validate().is_err()
                || input.policy_version != policy.version
                || [&input.a, &input.b]
                    .iter()
                    .any(|source| !sources.insert(fingerprint(&source.snapshot.body)))
            {
                return Err("invalid or dependent development sample");
            }
            if let Some(Label::Relation { kind, direction }) = row.reference {
                if kind
                    .endpoints(direction, &input.pair.a.0, &input.pair.b.0)
                    .is_err()
                {
                    return Err("invalid reference direction");
                }
            }
            if let Some(one) = &row.observation.one {
                let j = &one.judgement;
                if j.validate(&input.pair).is_err()
                    || j.provider != descriptor.provider
                    || j.model != descriptor.model
                    || j.model_revision != descriptor.revision
                    || j.prompt_version != classification::PROMPT
                    || j.confidence.calibrated.is_some()
                    || !j.evidence.is_empty()
                    || one.reading.is_some()
                {
                    return Err("observation is not an uncalibrated native Drex response");
                }
            }
        }
        Ok(cohort)
    }

    fn coverage(&self) -> Value {
        let kinds: BTreeSet<_> = self
            .rows
            .iter()
            .filter_map(|row| match row.reference {
                Some(Label::Relation { kind, .. }) => Some(kind),
                _ => None,
            })
            .collect();
        let tags = [
            "necessary_prerequisite",
            "sufficient_trigger",
            "evidence",
            "refinement",
            "reverse_direction",
        ];
        let missing_tags = tags
            .into_iter()
            .filter(|tag| !self.rows.iter().any(|r| r.tags.contains(*tag)))
            .collect::<Vec<_>>();
        let ambiguous = self.rows.iter().filter(|r| r.reference.is_none()).count();
        let negatives = self
            .rows
            .iter()
            .filter(|r| r.reference == Some(Label::NO_RELATION))
            .count();
        let directions = [Direction::AToB, Direction::BToA].map(|d| {
            self.rows.iter().any(
            |r| matches!(r.reference, Some(Label::Relation { direction, .. }) if direction == d)
        )
        });
        let languages = LANGUAGES.map(|l| self.rows.iter().filter(|r| r.language == l).count());
        let complete = kinds.len() == RelationKind::ALL.len()
            && ambiguous > 0
            && negatives > 0
            && missing_tags.is_empty()
            && directions.into_iter().all(|b| b)
            && languages.into_iter().all(|n| n > 0);
        json!({"complete":complete,"represented_kinds":kinds,"ambiguous":ambiguous,"no_relation":negatives,
            "missing_tags":missing_tags,"both_directions":directions.into_iter().all(|b| b),
            "language_counts":LANGUAGES.into_iter().zip(languages).collect::<BTreeMap<_,_>>()})
    }

    fn independent_of(&self, fit: &Cohort) -> bool {
        if self.review_sha256 == fit.review_sha256 {
            return false;
        }
        let ids: BTreeSet<_> = fit.rows.iter().map(|r| &r.id).collect();
        let families: BTreeSet<_> = fit.rows.iter().map(|r| &r.family).collect();
        let bodies: BTreeSet<_> = fit
            .rows
            .iter()
            .flat_map(|r| {
                [
                    &r.observation.input.a.snapshot.body,
                    &r.observation.input.b.snapshot.body,
                ]
            })
            .collect();
        self.rows.iter().all(|r| {
            !ids.contains(&r.id)
                && !families.contains(&r.family)
                && !bodies.contains(&r.observation.input.a.snapshot.body)
                && !bodies.contains(&r.observation.input.b.snapshot.body)
        })
    }
}

fn observed(row: &Row) -> Option<Verdict> {
    row.observation
        .one
        .as_ref()
        .map(|one| one.judgement.verdict)
}

fn correct(row: &Row) -> bool {
    match row.reference {
        Some(label) => observed(row) == Some(Verdict::Classified(label)),
        None => observed(row) == Some(Verdict::Abstain),
    }
}

// Use the actual router to determine eligibility without teaching the
// evaluation program a second copy of the native risk and evidence gates.
fn eligible_score(row: &Row, descriptor: &Descriptor, policy: &Policy) -> Option<f64> {
    let one = row.observation.one.as_ref()?;
    if one.judgement.verdict != Verdict::Classified(Label::NO_RELATION) {
        return None;
    }
    let info = classification::route(
        &policy.version,
        &row.observation.input,
        one,
        descriptor,
        policy,
    );
    (info.reasons == [EscalationReason::UncalibratedConfidence])
        .then_some(one.judgement.confidence.self_reported)
        .flatten()
}

fn rate(n: usize, d: usize) -> Value {
    if d == 0 {
        return json!({"numerator":n,"denominator":d,"rate":null,"wilson_95":null});
    }
    let p = n as f64 / d as f64;
    let d = d as f64;
    let z: f64 = 1.959963984540054;
    let denom = 1.0 + z * z / d;
    let center = (p + z * z / (2.0 * d)) / denom;
    let radius = z * (p * (1.0 - p) / d + z * z / (4.0 * d * d)).sqrt() / denom;
    json!({"numerator":n,"denominator":d as usize,"rate":p,
        "wilson_95":[(center-radius).max(0.0),(center+radius).min(1.0)]})
}

fn selective(rows: &[Row], scores: &[Option<f64>], threshold: f64) -> (usize, usize) {
    rows.iter()
        .zip(scores)
        .filter(|(_, score)| score.is_some_and(|s| s >= threshold))
        .fold((0, 0), |(n, wrong), (row, _)| {
            (n + 1, wrong + usize::from(!correct(row)))
        })
}

fn pathway(cohort: &Cohort, descriptor: &Descriptor, policy: &Policy, s2_bound: u64) -> Value {
    let mut accepted = 0;
    let mut correct_accepted = 0;
    let mut eligible = 0;
    let mut sampled = 0;
    for row in &cohort.rows {
        if let Some(one) = &row.observation.one {
            let route = classification::route(
                &policy.version,
                &row.observation.input,
                one,
                descriptor,
                policy,
            );
            if route.reasons.is_empty() {
                accepted += 1;
                correct_accepted += usize::from(correct(row));
            }
            if let Some(sample) = route.sample {
                eligible += 1;
                sampled += usize::from(sample.sampled);
            }
        }
    }
    let n = cohort.rows.len();
    json!({"s1_acceptance":rate(accepted,n),"s2_escalation":rate(n-accepted,n),
        "accepted_accuracy":rate(correct_accepted,accepted),"negative_audit":rate(sampled,eligible),
        "s2_reservation_baseline_microusd":n as u64*s2_bound,
        "s2_reservation_replay_microusd":(n-accepted) as u64*s2_bound,
        "s2_reservation_saved_microusd":accepted as u64*s2_bound})
}

fn accuracy(cohort: &Cohort) -> Value {
    let rows = &cohort.rows;
    let kind_correct = rows
        .iter()
        .filter(|r| match (r.reference, observed(r)) {
            (
                Some(Label::Relation { kind, .. }),
                Some(Verdict::Classified(Label::Relation { kind: actual, .. })),
            ) => kind == actual,
            _ => correct(r),
        })
        .count();
    let mut positive = 0;
    let mut fn_negative = 0;
    let mut directional = 0;
    let mut matched_kind = 0;
    let mut correct_direction = 0;
    let mut by_kind: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut by_language: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for row in rows {
        let group = match row.reference {
            Some(Label::Relation { kind, direction }) => {
                positive += 1;
                fn_negative +=
                    usize::from(observed(row) == Some(Verdict::Classified(Label::NO_RELATION)));
                if !kind.symmetric() {
                    directional += 1;
                    if let Some(Verdict::Classified(Label::Relation {
                        kind: actual,
                        direction: guess,
                    })) = observed(row)
                    {
                        if actual == kind {
                            matched_kind += 1;
                            correct_direction += usize::from(guess == direction);
                        }
                    }
                }
                serde_json::to_value(kind)
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .to_owned()
            }
            Some(Label::NoRelation {}) => "no_relation".into(),
            None => "ambiguous".into(),
        };
        let (errors, n) = by_kind.entry(group).or_default();
        *errors += usize::from(!correct(row));
        *n += 1;
        let (errors, n) = by_language.entry(&row.language).or_default();
        *errors += usize::from(!correct(row));
        *n += 1;
    }
    json!({"kind_or_outcome_accuracy":rate(kind_correct,rows.len()),
        "positive_kind_accuracy":rate(kind_correct - rows.iter().filter(|row|
            !matches!(row.reference, Some(Label::Relation{..})) && correct(row)).count(), positive),
        "joint_direction_accuracy":rate(correct_direction,directional),
        "direction_given_correct_kind":rate(correct_direction,matched_kind),
        "false_negative_no_relation":rate(fn_negative,positive),
        "errors_by_reference":by_kind.into_iter().map(|(key,(e,n))|(key,rate(e,n))).collect::<BTreeMap<_,_>>(),
        "errors_by_language":by_language.into_iter().map(|(key,(e,n))|(key,rate(e,n))).collect::<BTreeMap<_,_>>()})
}

pub(super) fn run_offline(
    root: &Path,
    cfg: &LunaOperations,
    policy: &Policy,
) -> Result<(), &'static str> {
    use crate::graph_v2::benchmark::digest;
    let descriptor = graph_drex::descriptor();
    let fit_bytes = fs::read(root.join("fit.json"))
        .map_err(|_| "reviewed development fit input is required")?;
    let fit = Cohort::read(&fit_bytes, "fit", &descriptor, policy)?;
    let fit_scores: Vec<_> = fit
        .rows
        .iter()
        .map(|row| eligible_score(row, &descriptor, policy))
        .collect();
    let mut thresholds: Vec<_> = fit_scores.iter().flatten().copied().collect();
    thresholds.sort_by(f64::total_cmp);
    thresholds.dedup();
    let mut choice = None;
    let mut curve = vec![];
    for threshold in thresholds {
        let (n, errors) = selective(&fit.rows, &fit_scores, threshold);
        curve.push(
            json!({"threshold":threshold,"coverage":rate(n,fit.rows.len()),"risk":rate(errors,n)}),
        );
        if choice.is_none() && errors == 0 && n >= MIN_FIT {
            choice = Some((threshold, n));
        }
    }
    let fit_hash = digest(&fit_bytes);
    let fit_coverage = fit.coverage();
    let fit_sufficient = fit_coverage["complete"] == true && choice.is_some();
    let mut report = json!({"state":if fit_sufficient {"fit_only"} else {"blocked"},
        "schema_version":VERSION,"fit_sha256":fit_hash,"operation":drex_calibration::binding(),
        "policy":drex_calibration::policy_key(policy),"descriptor":descriptor.key(),
        "fit_coverage":fit_coverage,"fit_accuracy":accuracy(&fit),"fit_risk_coverage":curve,
        "frozen_fit_threshold":choice.map(|(threshold,_)| threshold)});
    let path = root.join("validation.json");
    if path.exists() {
        let frozen_fit: Value = serde_json::from_slice(
            &fs::read(root.join("fit-report.json"))
                .map_err(|_| "freeze fit before opening validation")?,
        )
        .map_err(|_| "invalid frozen fit report")?;
        if report != frozen_fit {
            return Err("frozen fit report differs from the exact fit cohort, binary or policy");
        }
        let bytes = fs::read(path).map_err(|_| "cannot read validation data")?;
        let validation = Cohort::read(&bytes, "validation", &descriptor, policy)?;
        if !validation.independent_of(&fit) {
            return Err("fit and validation share case, source, family or review identities");
        }
        let coverage = validation.coverage();
        let (_, pair, reading) = bounds(cfg);
        let s2_cost = pair - 2 * reading;
        report["state"] = json!("blocked");
        report["validation"] = json!({"sha256":digest(&bytes),"coverage":coverage,
            "accuracy":accuracy(&validation),"baseline_routing":pathway(&validation,&descriptor,policy,s2_cost)});
        if let Some((minimum_confidence, fit_eligible)) = choice.filter(|_| fit_sufficient) {
            let mut counts: BTreeMap<_, Validation> = LANGUAGES
                .into_iter()
                .map(|language| {
                    (
                        language.to_owned(),
                        Validation {
                            eligible: 0,
                            errors: 0,
                        },
                    )
                })
                .collect();
            for row in &validation.rows {
                if eligible_score(row, &descriptor, policy)
                    .is_some_and(|score| score >= minimum_confidence)
                {
                    let counter = counts.get_mut(&row.language).unwrap();
                    counter.eligible += 1;
                    counter.errors += usize::from(!correct(row));
                }
            }
            let per_language = counts
                .iter()
                .map(|(language, c)| {
                    (
                        language,
                        json!({"risk":rate(c.errors,c.eligible),
                    "zero_error_familywise_upper_95":(c.eligible > 0 && c.errors == 0)
                        .then(|| 1.0 - (0.05_f64/3.0).powf(1.0/c.eligible as f64)),
                    "minimum_validated_count":MIN_VALIDATION_PER_LANGUAGE}),
                    )
                })
                .collect::<BTreeMap<_, _>>();
            report["validation"]["selective_risk_by_language"] = json!(per_language);
            let eligible: usize = counts.values().map(|c| c.eligible).sum();
            let errors: usize = counts.values().map(|c| c.errors).sum();
            report["validation"]["frozen_threshold"] = json!({"threshold":minimum_confidence,
                "coverage":rate(eligible,validation.rows.len()),"risk":rate(errors,eligible)});
            let receipt = DrexCalibration {
                version: VERSION.into(),
                descriptor: descriptor.key(),
                operation: drex_calibration::binding().into(),
                policy: drex_calibration::policy_key(policy),
                fit_sha256: fit_hash,
                validation_sha256: digest(&bytes),
                fit_review_sha256: fit.review_sha256,
                validation_review_sha256: validation.review_sha256.clone(),
                minimum_confidence,
                fit_eligible,
                validation: counts,
            };
            let mut calibrated = policy.clone();
            if coverage["complete"] == true
                && drex_calibration::install(&mut calibrated, &descriptor, receipt.clone()).is_ok()
            {
                report["state"] = json!("qualified");
                report["validation"]["validated_routing"] =
                    pathway(&validation, &descriptor, &calibrated, s2_cost);
                atomic_json(&root.join("calibration.json"), &json!(receipt));
            }
        }
    }
    atomic_json(&root.join("calibration-report.json"), &report);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn native_example() -> Observation {
        let (_, result, _, _) = super::super::tests::offline_case(15, false, false, false);
        serde_json::from_value(result["semantic"]["observations"][0].clone()).unwrap()
    }

    fn fixture_cohort(split: &str, eligible_per_language: usize, example: &Observation) -> Value {
        let mut rows = Vec::new();
        let positive = RelationKind::ALL.into_iter().enumerate().map(|(i, kind)| {
            Some(Label::Relation {
                kind,
                direction: if kind.symmetric() {
                    Direction::Symmetric
                } else if i % 2 == 0 {
                    Direction::AToB
                } else {
                    Direction::BToA
                },
            })
        });
        for (index, reference) in
            std::iter::repeat_n(Some(Label::NO_RELATION), eligible_per_language * 3)
                .chain(positive)
                .chain([None])
                .enumerate()
        {
            let id = format!("{split}-{index}");
            let mut observation = example.clone();
            observation.input.pair.id = id.clone();
            observation
                .input
                .a
                .snapshot
                .body
                .push_str(&format!("\nFixture only: {id}-A."));
            observation
                .input
                .b
                .snapshot
                .body
                .push_str(&format!("\nFixture only: {id}-B."));
            let judgement = &mut observation.one.as_mut().unwrap().judgement;
            judgement.candidate_id = id.clone();
            judgement.verdict = reference
                .map(Verdict::Classified)
                .unwrap_or(Verdict::Abstain);
            judgement.uncertainties = if matches!(reference, Some(Label::Relation { .. })) {
                vec![EscalationReason::MissingEvidence]
            } else {
                vec![]
            };
            judgement.confidence.self_reported = Some(0.9);
            rows.push(json!({"id":id,"family":id,"language":LANGUAGES[index % LANGUAGES.len()],
                "tags":["necessary_prerequisite","sufficient_trigger","evidence","refinement","reverse_direction"],
                "reference":reference,"observation":observation}));
        }
        json!({"schema_version":DATASET,"split":split,"descriptor":graph_drex::descriptor().key(),
            "operation":drex_calibration::binding(),"reviewers":["offline fixture A","offline fixture B"],
            "review_sha256":fingerprint(&("fixture-only",split)),"adjudication":"offline fixture only",
            "rows":rows})
    }

    fn report(root: &Path, fit: &Value, validation: Option<&Value>) -> Value {
        fs::write(root.join("fit.json"), serde_json::to_vec(fit).unwrap()).unwrap();
        let cfg = luna_operations();
        let policy = routing_policy(&cfg);
        if let Some(validation) = validation {
            run_offline(root, &cfg, &policy).unwrap();
            fs::rename(
                root.join("calibration-report.json"),
                root.join("fit-report.json"),
            )
            .unwrap();
            fs::write(
                root.join("validation.json"),
                serde_json::to_vec(validation).unwrap(),
            )
            .unwrap();
        }
        run_offline(root, &cfg, &policy).unwrap();
        serde_json::from_slice(&fs::read(root.join("calibration-report.json")).unwrap()).unwrap()
    }

    #[test]
    fn fit_is_fixed_before_independent_validation_and_thin_or_wrong_evidence_blocks() {
        let example = native_example();
        let fit = fixture_cohort("fit", 6, &example);
        let fit_root = tempfile::tempdir().unwrap();
        let report_fit = report(fit_root.path(), &fit, None);
        assert_eq!(report_fit["state"], "fit_only");
        assert!(!fit_root.path().join("calibration.json").exists());

        let thin = tempfile::tempdir().unwrap();
        let report_thin = report(
            thin.path(),
            &fit,
            Some(&fixture_cohort("validation", 79, &example)),
        );
        assert_eq!(report_thin["state"], "blocked");
        assert!(!thin.path().join("calibration.json").exists());

        let mut validation = fixture_cohort("validation", 80, &example);
        let clean = tempfile::tempdir().unwrap();
        let qualified = report(clean.path(), &fit, Some(&validation));
        assert_eq!(qualified["state"], "qualified");
        assert_eq!(
            qualified["frozen_fit_threshold"],
            report_fit["frozen_fit_threshold"]
        );
        assert_eq!(
            qualified["validation"]["frozen_threshold"]["risk"]["numerator"],
            0
        );
        assert!(
            qualified["validation"]["validated_routing"]["s2_reservation_saved_microusd"]
                .as_u64()
                .unwrap()
                > 0
        );

        let receipt: DrexCalibration =
            serde_json::from_slice(&fs::read(clean.path().join("calibration.json")).unwrap())
                .unwrap();
        let cfg = luna_operations();
        let descriptor = graph_drex::descriptor();
        let mut policy = routing_policy(&cfg);
        drex_calibration::install(&mut policy, &descriptor, receipt.clone()).unwrap();
        let mut restored: Observation =
            serde_json::from_value(validation["rows"][0]["observation"].clone()).unwrap();
        let base = restored.input.pair.id.clone();
        let one = restored.one.as_ref().unwrap();
        let evaluate = |suffix: usize| {
            classification::route(
                &format!("{base}-{suffix}"),
                &restored.input,
                one,
                &descriptor,
                &policy,
            )
        };
        assert!((0..64).map(evaluate).any(|route| route.reasons.is_empty()));
        assert!((0..64)
            .map(evaluate)
            .any(|route| route.reasons == [EscalationReason::NegativeAudit]));
        restored
            .one
            .as_mut()
            .unwrap()
            .judgement
            .confidence
            .self_reported = Some(0.89);
        assert!(classification::route(
            &base,
            &restored.input,
            restored.one.as_ref().unwrap(),
            &descriptor,
            &policy
        )
        .reasons
        .contains(&EscalationReason::LowConfidence));
        assert!(classification::route(
            &base,
            &example.input,
            example.one.as_ref().unwrap(),
            &descriptor,
            &policy
        )
        .reasons
        .contains(&EscalationReason::MissingEvidence));

        let mut changed = policy.clone();
        changed.seed += 1;
        assert!(!receipt.matches(&descriptor, &changed));
        let mut changed = receipt.clone();
        changed.operation = fingerprint(&"different wire schema");
        assert!(!changed.matches(&descriptor, &policy));
        let mut changed = descriptor.clone();
        changed.max_batch -= 1;
        assert!(!receipt.matches(&changed, &policy));

        validation["rows"][0]["reference"] = json!({
            "outcome":"relation","kind":"duplicates","direction":"symmetric"
        });
        let wrong = tempfile::tempdir().unwrap();
        let report_wrong = report(wrong.path(), &fit, Some(&validation));
        assert_eq!(report_wrong["state"], "blocked");
        assert_eq!(
            report_wrong["validation"]["frozen_threshold"]["risk"]["numerator"],
            1
        );
        assert!(!wrong.path().join("calibration.json").exists());

        validation["rows"][0]["family"] = fit["rows"][0]["family"].clone();
        let fit_parsed = Cohort::read(
            &serde_json::to_vec(&fit).unwrap(),
            "fit",
            &descriptor,
            &policy,
        )
        .unwrap();
        let validation_parsed = Cohort::read(
            &serde_json::to_vec(&validation).unwrap(),
            "validation",
            &descriptor,
            &policy,
        )
        .unwrap();
        assert!(!validation_parsed.independent_of(&fit_parsed));
    }
}
