import { useEffect, useState } from "react";
import { cognitiveGraph, type Relation } from "../../client/cognitive-graph";
import { translate, useT } from "../../i18n";
import { useGraphState } from "./graph-context";
import type { ConnectionStatus } from "./connection-relations";

export function verificationLabel(status: Relation["status"]) {
  switch (status) {
    case "verified": return translate("Verified");
    case "suggested": return translate("Suggested");
    case "stale": return translate("Stale");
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

  return <>
    <p className="note"><strong>{verificationLabel(edge.status)}</strong>{edge.diagnostic && <> · {t("Diagnostic")}</>}</p>
    {edge.status === "stale" && <p className="note">{t("A source changed. This relationship is from an earlier revision.")}</p>}
    <dl className="kv">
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
