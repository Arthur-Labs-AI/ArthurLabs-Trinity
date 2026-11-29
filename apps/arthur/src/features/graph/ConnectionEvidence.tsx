import { useEffect, useId, useState } from "react";
import type { Cg25Related, Cg25Relation, Cg25Tier, Relation } from "@arthur/contracts";
import { useArthurClient } from "../../hooks/use-arthur-client";
import { graphKeysNeededMessage } from "../../i18n/graph-analysis-text";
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
  const client = useArthurClient();
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const a = edge.agreement;
  const decide = async (accept: boolean) => {
    setBusy(true);
    setFailure(null);
    try {
      await client.decideTieredRelation(projectId, edge.id, accept);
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

/**
 * A cost in micro-USD for display. Rounding to cents showed a real spend of a
 * fraction of a cent as "USD 0.00", which reads as free: amounts under a cent
 * keep four decimals, and anything smaller still is shown as under USD 0.0001.
 * Only nothing at all is USD 0.00.
 */
export const analysisUsd = (microusd: number) => {
  if (microusd <= 0) return "USD 0.00";
  if (microusd < 100) return "< USD 0.0001";
  const usd = microusd / 1_000_000;
  return `USD ${usd < 0.01 ? usd.toFixed(4) : usd.toFixed(2)}`;
};

export function GraphAnalysisState({ eligible }: { eligible: boolean }) {
  const { processing, cancelAnalysis, consent, inferring, notice, error } = useGraphState();
  const { active } = useProjects();
  const [setupProject, setSetupProject] = useState<string | null>(null);
  const [detailsOpen, setDetailsOpen] = useState(false);
  const detailsId = useId();
  const t = useT();
  if (!eligible || !processing) return null;

  const { phase, progress, running, spend } = processing;
  const pending = progress?.dirty_sources ?? 0;
  const reviewOnly = progress?.review_only_sources ?? 0;
  const incomplete = Math.max(0, (progress?.incomplete_sources ?? 0) - reviewOnly);
  const incompleteClaims = progress?.sources_without_complete_claims ?? 0;
  const previousInterrupted = !running && Boolean(progress?.jobs.running) && phase !== "interrupted";
  const cannotRetry = !processing.providerChanged && !running && incomplete > 0 && progress?.can_resume === false;
  const keysMessage = processing.credentialsMissing ? graphKeysNeededMessage(processing) : null;
  const setupNeeded = active && !keysMessage && !processing.embeddingReady;
  const failure = error ?? (processing.error ? graphStatus(processing) : null);
  const phaseMessage = phase ? graphStatus(processing) : null;
  const status = failure ?? (running
    ? t(phase === "cancelling" ? "Stopping analysis…" : "Analyzing connections…")
    : notice ?? keysMessage ?? (inferring && !consent ? t("Starting analysis…") : phaseMessage));
  const usage = spend && processing.enrolled ? spend.reportedAtConfiguredRatesMicrousd : null;
  const unconfirmed = spend?.unresolvedUsageMicrousd ?? 0;
  const reserved = (spend?.outstandingReservationsMicrousd ?? 0) + (spend?.priorUnsettledEnvelopesMicrousd ?? 0);
  const summaries = [
    pending > 0 && t("{count} queued", { count: pending }),
    incomplete > 0 && t("{count} incomplete", { count: incomplete }),
    reviewOnly > 0 && t("{count} awaiting review", { count: reviewOnly }),
  ].filter((value): value is string => Boolean(value));
  const notes = [
    running && !failure && phaseMessage,
    incompleteClaims > 0 && t("Claim extraction was incomplete for {count} of these sources.", { count: incompleteClaims }),
    cannotRetry && status !== t("No work can be retried for these source revisions.") && t("No work can be retried for these source revisions."),
    previousInterrupted && t("The previous analysis was interrupted. Connect All can resume the saved queue."),
    processing.languageProvider === "opencode" && t("Graph language model: OpenCode Go / Muse Spark 1.3 Contributor."),
    processing.budgetUnlimited && t("This project has no total monetary ceiling. Usage and unknown requests are still recorded."),
  ].filter((value): value is string => Boolean(value));
  const hasDetails = notes.length > 0 || usage !== null || unconfirmed > 0 || reserved > 0;
  const showDetails = hasDetails && detailsOpen;
  if (!status && !setupNeeded && !hasDetails && summaries.length === 0) return null;

  return <div className="graph-analysis-panel">
    {(status || summaries.length > 0 || usage !== null || hasDetails || running) && <div className="graph-analysis-bar">
      <div className="graph-analysis-progress" role={failure ? "alert" : "status"}>
        {status && <p className="graph-analysis-status">{status}</p>}
        {summaries.length > 0 && <p className="graph-analysis-counts">
          {summaries.map((summary) => <span key={summary}>{summary}</span>)}
        </p>}
      </div>
      <div className="graph-analysis-actions">
        {usage !== null && <p className="graph-analysis-cost">{t("Estimated cost, all projects")} <strong>{analysisUsd(usage)}</strong></p>}
        {hasDetails && <button type="button" className="btn ghost" aria-label={t("Analysis details")}
          aria-expanded={showDetails} aria-controls={detailsId} onClick={() => setDetailsOpen(!detailsOpen)}>{t("Details")}</button>}
        {running && <button type="button" className="btn ghost" aria-label={t("Cancel analysis")}
          disabled={phase === "cancelling"} onClick={() => void cancelAnalysis()}>{t("Cancel")}</button>}
      </div>
    </div>}
    {keysMessage && keysMessage !== status && <p className="note graph-analysis-setup">{keysMessage}</p>}
    {setupNeeded && <div className="graph-analysis-setup">
      {setupProject === active.id
        ? <GraphEmbeddingSetup key={active.id} project={active} onClose={() => setSetupProject(null)} />
        : <>
          <p className="note">{processing.embeddingMode === "local"
            ? t("Local embeddings are unavailable. Check the model in Graph setup.")
            : t("Open the project's Graph setup and allow cloud embeddings on this device.")}</p>
          <button type="button" className="btn ghost" onClick={() => setSetupProject(active.id)}>{t("Open Graph setup")}</button>
        </>}
    </div>}
    {hasDetails && <div className="graph-analysis-details" id={detailsId} hidden={!showDetails}>
      {showDetails && <>
        {notes.map((note) => <p className="note" key={note}>{note}</p>)}
        {usage !== null && <p className="note">{t("Estimate based on reported usage and configured rates.")}</p>}
        {(unconfirmed > 0 || reserved > 0) && <dl>
          {unconfirmed > 0 && <><dt>{t("Held for unconfirmed usage")}</dt><dd>{analysisUsd(unconfirmed)}</dd></>}
          {reserved > 0 && <><dt>{t("Unsettled reservations")}</dt><dd>{analysisUsd(reserved)}</dd></>}
        </dl>}
      </>}
    </div>}
  </div>;
}

export function ConnectionEvidence({ edge, projectId }: { edge: Relation; projectId: string }) {
  const t = useT();
  const client = useArthurClient();
  const [history, setHistory] = useState<{ key: string; items?: Relation[] }>();
  const key = `${projectId}:${edge.id}:${edge.version}:${edge.status}`;
  useEffect(() => {
    let active = true;
    void client.getRelationHistory(projectId, edge.id, edge.version).then(
      (items) => { if (active) setHistory({ key, items }); },
      () => { if (active) setHistory({ key }); },
    );
    return () => { active = false; };
  }, [client, edge.id, edge.version, key, projectId]);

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
