import { useEffect, useState } from "react";
import { cognitiveGraph, type Cg25Related, type Cg25Relation, type Cg25Tier, type Relation } from "../../client/cognitive-graph";
import { translate, useT } from "../../i18n";
import { GraphEmbeddingSetup } from "../projects/GraphEmbeddingSetup";
import { useProjects } from "../projects/projects-context";
import { useGraphState } from "./graph-context";
import { CG25_TIERS, type ConnectionStatus } from "./connection-relations";
import { RELATION_LABELS } from "./relation-style";
import { graphStatus } from "./use-graph";

export function verificationLabel(status: Relation["status"]) {
  switch (status) {
    case "verified": return translate("Verified");
    case "suggested": return translate("Suggested");
    case "stale": return translate("Stale");
    case "deferred": return translate("Deferred");
    default: return translate("Review required");
  }
}

export function VerificationFilter({ value, choose }: { value: ConnectionStatus; choose: (status: ConnectionStatus) => void }) {
  const t = useT();
  return <div className="seg flat connection-verification" role="group" aria-label={t("Verification status")}>
    <button type="button" aria-pressed={value === "all"} onClick={() => choose("all")}>{t("All")}</button>
    <button type="button" aria-pressed={value === "verified"} onClick={() => choose("verified")}>{t("Verified")}</button>
    <button type="button" aria-pressed={value === "suggested"} onClick={() => choose("suggested")}>{t("Suggested")}</button>
  </div>;
}

export function tierLabel(tier: Cg25Tier) {
  switch (tier) {
    case "related": return translate("Related");
    case "possible": return translate("Possible");
    case "agreed": return translate("Agreed");
    case "confirmed": return translate("Confirmed");
  }
}

const TIER_MEANINGS: Record<Cg25Tier, string> = {
  related: "Similar ideas by meaning. No relationship type has been proposed.",
  possible: "A proposed relationship with exact source evidence. Not independently agreed.",
  agreed: "Independent semantic signals agree on the same propositions and every native check passed. Agreement is not proof.",
  confirmed: "You accepted this relationship for these exact revisions.",
};

/** CGv2.5 tiers replace the legacy verification filter when the project has tiered output. */
export function TierFilter({ value, choose, counts }: { value: ConnectionStatus; choose: (status: ConnectionStatus) => void; counts: readonly (readonly [Cg25Tier, number])[] }) {
  const t = useT();
  const count = (tier: Cg25Tier) => counts.find(([name]) => name === tier)?.[1] ?? 0;
  return <div className="seg flat connection-verification" role="group" aria-label={t("Relationship confidence")}>
    <button type="button" aria-pressed={value === "all"} onClick={() => choose("all")}>{t("All")}</button>
    {CG25_TIERS.map((tier) => <button key={tier} type="button" data-tier={tier} aria-pressed={value === tier} onClick={() => choose(tier)}>
      {tierLabel(tier)} <span className="n">{count(tier)}</span>
    </button>)}
  </div>;
}

const HELD_BY: Record<string, string> = {
  drex_disagrees: "Drex System One labelled the cited propositions differently.",
  no_independent_signal: "No independent classification exists for the cited propositions.",
  high_impact_verification_required: "This relationship type needs an additional independent verifier, which is not configured.",
  verifier_refutes: "The independent verifier disagreed.",
  verifier_uncertain: "The independent verifier could not decide.",
  reasoner_uncertain: "The reasoner marked this relationship as highly uncertain.",
};

export function RelatedEvidence({ edge }: { edge: Cg25Related }) {
  const t = useT();
  return <>
    <p className="note"><strong>{tierLabel("related")}</strong> · {t("Similarity {value}", { value: edge.similarity.toFixed(2) })}</p>
    <p className="note">{t(TIER_MEANINGS.related)}</p>
  </>;
}

export function Cg25Evidence({ edge, projectId, decided }: { edge: Cg25Relation; projectId: string; decided: () => void }) {
  const t = useT();
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const a = edge.agreement;
  const decide = async (accept: boolean) => {
    setBusy(true);
    setFailure(null);
    try {
      await cognitiveGraph.decide(projectId, edge.id, accept);
      decided();
    } catch {
      setFailure(t("A source changed or this relationship was already decided. Refresh to see the current state."));
    } finally {
      setBusy(false);
    }
  };
  return <div className={`cg25-evidence tier-${edge.tier}`} data-tier={edge.tier}>
    <p className="note"><strong>{tierLabel(edge.tier)}</strong>
      {edge.uncertainty === "high" && <> · {t("High uncertainty")}</>}
      {a?.high_impact && <> · {t("High-impact type")}</>}
    </p>
    <p className="note">{t(TIER_MEANINGS[edge.tier])}</p>
    {a?.held_by && <p className="note">{t(HELD_BY[a.held_by] ?? "A required agreement check was not satisfied.")}</p>}
    <dl className="kv">
      <dt>{t("Direction")}</dt>
      <dd>{edge.direction === "symmetric" ? `${edge.source.title} ↔ ${edge.target.title}` : `${edge.source.title} → ${edge.target.title}`}</dd>
      <dt>{t("Drex System One")}</dt>
      <dd>{a?.drex_agrees ? t("Agrees on the cited propositions") : a?.drex_silent ? t("No vote on the cited propositions") : t("Disagrees")}
        {!!a?.drex_disagrees.length && <> ({a.drex_disagrees.map((k) => k === "no_relation" ? t("no relationship") : RELATION_LABELS[k as keyof typeof RELATION_LABELS] ?? k).join(", ")})</>}</dd>
      {a?.verifier && <><dt>{t("Independent verifier")}</dt><dd>{a.verifier}</dd></>}
      {edge.competing.kind && edge.competing.kind !== "none" && <><dt>{t("Competing reading")}</dt>
        <dd>{edge.competing.kind === "no_relation" ? t("no relationship") : RELATION_LABELS[edge.competing.kind as keyof typeof RELATION_LABELS] ?? edge.competing.kind}{edge.competing.why ? ` — ${edge.competing.why}` : ""}</dd></>}
      <dt>{t("Uncertainty")}</dt><dd>{edge.uncertainty ?? "—"}</dd>
      <dt>{t("Source revision")}</dt><dd><code>{edge.source.revision}</code></dd>
      <dt>{t("Target revision")}</dt><dd><code>{edge.target.revision}</code></dd>
      <dt>{t("Version")}</dt><dd>{edge.version}</dd>
    </dl>
    <h3>{t("Source evidence")}</h3>
    {[edge.source, edge.target].map((end) => <div key={end.object} className="cg25-quotes">
      <p className="note"><strong>{end.title}</strong></p>
      {end.quotes.map((quote, index) => <blockquote key={index}>{quote}</blockquote>)}
    </div>)}
    {edge.tier !== "confirmed" && <div className="row-actions">
      <button type="button" className="btn" disabled={busy} onClick={() => void decide(true)}>{t("Confirm relationship")}</button>
      <button type="button" className="btn ghost" disabled={busy} onClick={() => void decide(false)}>{t("Reject")}</button>
    </div>}
    {failure && <p role="alert" className="note">{failure}</p>}
  </div>;
}

export function GraphAnalysisConsent({ mobile = false }: { mobile?: boolean }) {
  const { consent } = useGraphState();
  const t = useT();
  if (!consent) return null;
  const button = mobile ? "m-pbtn" : "btn";
  return <div className="ai-confirm graph-analysis-consent" role="group" aria-label={t("Graph analysis consent")}>
    <p>{consent.message}</p>
    <button type="button" className={`${button} primary`} onClick={() => consent.answer(true)}>{t("Run graph analysis")}</button>
    <button type="button" className={`${button} ghost`} onClick={() => consent.answer(false)}>{t("Cancel")}</button>
  </div>;
}

export function GraphAnalysisState({ eligible }: { eligible: boolean }) {
  const { processing, cancelAnalysis, inferring, notice, error } = useGraphState();
  const { active } = useProjects();
  const [setupProject, setSetupProject] = useState<string | null>(null);
  const t = useT();
  if (!eligible || !processing) return null;
  const pending = processing.progress?.dirty_sources ?? 0;
  const reviewOnly = processing.progress?.review_only_sources ?? 0;
  const incomplete = Math.max(0, (processing.progress?.incomplete_sources ?? 0) - reviewOnly);
  const incompleteClaims = processing.progress?.sources_without_complete_claims ?? 0;
  const previousInterrupted = !processing.running && Boolean(processing.progress?.jobs.running);
  const phase = processing.phase;
  const spend = processing.spend;
  const needKeys = !processing.openaiConfigured || !processing.drexConfigured || processing.languageProviderConfigured === false;
  return <div className="graph-analysis-consent" aria-live="polite">
    {!inferring && !notice && !error && phase &&
      <p role={processing.error ? "alert" : "status"} className="note">{graphStatus(processing)}</p>}
    {needKeys && <p className="note">{t(processing.languageProvider === "opencode"
      ? "Graph analysis needs OpenCode Go, OpenAI embeddings, and Drex keys in Settings → AI & Voice."
      : "Add OpenAI and Drex keys in Settings → AI & Voice to run graph analysis.")}</p>}
    {active && !needKeys && !processing.embeddingReady && (
      setupProject === active.id
        ? <GraphEmbeddingSetup key={active.id} project={active} onClose={() => setSetupProject(null)} />
        : <>
          <p className="note">{t("Open the project's Graph setup and allow cloud embeddings on this device.")}</p>
          <button type="button" className="btn ghost" onClick={() => setSetupProject(active.id)}>{t("Open Graph setup")}</button>
        </>
    )}
    {processing.languageProvider === "opencode" && <p className="note">{t("Graph language model: OpenCode Go / Muse Spark 1.3 Contributor.")}</p>}
    {processing.budgetUnlimited && <p className="note">{t("This project has no total monetary ceiling. Usage and unknown requests are still recorded.")}</p>}
    {pending > 0 && <p className="note">{t("{count} sources are queued.", { count: pending })}</p>}
    {incomplete > 0 && <p className="note">{t("{count} sources finished with incomplete analysis.", { count: incomplete })}</p>}
    {reviewOnly > 0 && <p className="note">{t("{count} sources have suggestions awaiting review.", { count: reviewOnly })}</p>}
    {incompleteClaims > 0 && <p className="note">{t("Claim extraction was incomplete for {count} of these sources.", { count: incompleteClaims })}</p>}
    {!processing.providerChanged && !processing.running && incomplete > 0 && processing.progress?.can_resume === false && !notice &&
      <p className="note">{t("No work can be retried for these source revisions.")}</p>}
    {previousInterrupted && phase !== "interrupted" && <p className="note">{t("The previous analysis was interrupted. Connect All can resume the saved queue.")}</p>}
    {spend && processing.enrolled && <p className="note">{t("Reported usage at configured rates so far: USD {amount}.", {
      amount: (spend.reportedAtConfiguredRatesMicrousd / 1_000_000).toFixed(6),
    })}</p>}
    {spend && spend.unresolvedUsageMicrousd > 0 && <p className="note">{t("Held for requests without confirmed usage: USD {amount}.", {
      amount: (spend.unresolvedUsageMicrousd / 1_000_000).toFixed(6),
    })}</p>}
    {spend && spend.outstandingReservationsMicrousd + spend.priorUnsettledEnvelopesMicrousd > 0 &&
      <p className="note">{t("Unsettled analysis reservations: USD {amount}.", {
        amount: ((spend.outstandingReservationsMicrousd + spend.priorUnsettledEnvelopesMicrousd) / 1_000_000).toFixed(6),
      })}</p>}
    {processing.running && <button type="button" className="btn ghost" disabled={phase === "cancelling"}
      onClick={() => void cancelAnalysis()}>{t("Cancel analysis")}</button>}
  </div>;
}

export function ConnectionEvidence({ edge, projectId }: { edge: Relation; projectId: string }) {
  const t = useT();
  const [history, setHistory] = useState<{ key: string; items?: Relation[] }>();
  const key = `${projectId}:${edge.id}:${edge.version}:${edge.status}`;
  useEffect(() => {
    let active = true;
    void cognitiveGraph.history(projectId, edge.id, edge.version).then(
      (items) => { if (active) setHistory({ key, items }); },
      () => { if (active) setHistory({ key }); },
    );
    return () => { active = false; };
  }, [edge.id, edge.version, key, projectId]);

  const historicalReview = edge.reason === "grounded" && edge.verificationDiagnostics?.includes("historical_policy_requires_proposition_review");
  const semanticLabel = historicalReview ? "Historical assessment; review required" : edge.reason === "grounded" ? "Native evidence supported" : edge.reason === "ambiguous_primary" ? "Ambiguous" : edge.reason === "semantic_interpretation_mismatch" ? "Interpretation disputed" : undefined;
  return <>
    <p className="note"><strong>{verificationLabel(edge.status)}</strong>{edge.status === "suggested" && semanticLabel && <> · {t(semanticLabel)}</>}{edge.diagnostic && <> · {t("Diagnostic")}</>}</p>
    {edge.status === "suggested" && edge.reason === "semantic_interpretation_mismatch" &&
      <p className="note">{t("The evidence review disagreed with this proposed relationship. Review the source evidence before using it.")}</p>}
    {edge.status === "suggested" && edge.reason === "grounded" && edge.verifier && !historicalReview &&
      <p className="note">{t("The evidence review supported this proposal. It remains a diagnostic suggestion.")}</p>}
    {historicalReview && <p className="note">{t("Historical evidence supported this proposal. Current proposition checks require review; the historical assessment is preserved.")}</p>}
    {edge.status === "deferred" && <p className="note">{t("Verification did not complete. This proposal has no supported evidence decision.")}</p>}
    {edge.status === "deferred" && edge.reason === "invalid_citation" && <p className="note">{t("The verifier selected an invalid source citation. No evidence support was accepted.")}</p>}
    {edge.status === "deferred" && edge.reason === "truncated" && <p className="note">{t("The verifier response reached its output limit. No evidence support was accepted.")}</p>}
    {edge.status === "suggested" && edge.reason === "ambiguous_primary" &&
      <p className="note">{t("The evidence review could not establish one clear relationship. Review the source evidence.")}</p>}
    {!!edge.verificationDiagnostics?.length && <details>
      <summary>{t("Evidence review checks")}</summary>
      <ul>{edge.verificationDiagnostics.map((code) => <li key={code}>{t(
        code === "historical_policy_requires_proposition_review" ? "The earlier policy did not establish the selected action or governing endpoints." :
        code === "selected_proposition_proof_missing" ? "Evidence for the selected propositions is missing." :
        code === "selected_predicate_not_source_bound" || code === "selected_predicate_not_cited" ? "The predicate is not bound to this selected source assertion." :
        code === "contradiction_action_identity_not_established" ? "The claims do not establish the same action; a shared topic is insufficient." :
        code === "supersession_endpoint_not_governing_rule" ? "Both replacement endpoints must be governing propositions." :
        code === "explicit_displacement_not_source_bound" ? "Explicit replacement evidence is missing from the source." :
        code === "subject_link_not_established" || code === "contradiction_subject_identity_not_established" ? "The sources could not be linked to the same subject." :
        code === "projection_modality_mismatch" || code === "refinement_projection_incompatible" ? "The claims have incompatible commitments or qualifiers." :
        code === "primary_kind_or_direction_disagreement" || code === "independent_reading_disagreement" ? "The independent review interpreted the relationship differently." :
        code.startsWith("rival_unresolved:") ? "Another relationship interpretation remains unresolved." :
        code === "assessment_unavailable" || code === "proof_unavailable" ? "A complete evidence assessment is unavailable." :
        "A required evidence check was not satisfied."
      )}</li>)}</ul>
    </details>}
    {edge.status === "stale" && <p className="note">{t("A source changed. This relationship is from an earlier revision.")}</p>}
    <dl className="kv">
      {edge.evidencePolicy && <><dt>{t("Evidence policy")}</dt><dd><code>{edge.evidencePolicy}</code></dd></>}
      <dt>{t("Direction")}</dt><dd>{edge.direction === "symmetric" ? "↔" : "→"}</dd>
      <dt>{t("Source revision")}</dt><dd><code>{edge.sourceRevision}</code></dd>
      <dt>{t("Target revision")}</dt><dd><code>{edge.targetRevision}</code></dd>
      {edge.classification && <><dt>{t("Classifier")}</dt><dd>{edge.classification.provider} / {edge.classification.model}</dd></>}
      {edge.systemOne?.confidence != null && <><dt>{t("System One confidence")}</dt><dd>{Math.round(edge.systemOne.confidence * 100)}%</dd></>}
      {edge.verifier && <><dt>{t("Verifier")}</dt><dd>{edge.verifier}</dd></>}
    </dl>
    <h3>{t("Source evidence")}</h3>
    {edge.evidence.length === 0 && <p>{t("No source citations were recorded.")}</p>}
    {[{ claim: edge.source, statement: edge.sourceStatement }, { claim: edge.target, statement: edge.targetStatement }].map(({ claim, statement }) => (
      <div key={claim}>
        {!edge.evidence.some((item) => item.claim === claim && item.span.quote === statement) && <p className="note">{statement}</p>}
        {edge.evidence.filter((item) => item.claim === claim).map(({ span }, index) => <blockquote key={index}>{span.quote}</blockquote>)}
      </div>
    ))}
    <details>
      <summary>{t("Revision history")}</summary>
      {history?.key !== key ? <p role="status">{t("Loading…")}</p> : history.items === undefined
        ? <p role="alert">{t("Could not read graph history.")}</p>
        : history.items.length === 0 ? <p>{t("No earlier relationship revisions.")}</p>
          : history.items.map((item) => <div key={item.version}>
            <p>{verificationLabel(item.status)} · <time dateTime={item.updatedAt}>{item.updatedAt}</time></p>
            {item.evidence.map(({ span }, index) => <blockquote key={index}>{span.quote}</blockquote>)}
          </div>)}
    </details>
  </>;
}
