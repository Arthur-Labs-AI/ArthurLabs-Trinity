import { useCallback, useEffect, useState } from "react";
import type { GraphDiagnostics } from "@arthur/contracts";
import { useArthurClient } from "../../hooks/use-arthur-client";
import "./diagnostics.css";
import { useT, translate } from "../../i18n";

const n = (totals: Record<string, number>, key: string): number => totals[key] ?? 0;

/**
 * What Automatic Connections has actually done since Arthur started, in counts and codes. It exists because "nothing was connected" had
 * several indistinguishable causes (nothing to compare, everything rejected, the provider failed, the event never arrived). It shows no
 * idea text, no prompt, no answer and no key: the native layer never produces any.
 */
export function GraphDiagnosticsPanel({ variant, refreshKey }: { variant: "desktop" | "mobile"; refreshKey: unknown }) {
  const t = useT();
  const client = useArthurClient();
  const [data, setData] = useState<GraphDiagnostics | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [open, setOpen] = useState(false);

  const load = useCallback(() => {
    client.getGraphIntegrationDiagnostics().then(
      (next) => {
        setData(next);
        setError(null);
      },
      (failure: unknown) => setError(failure instanceof Error ? failure.message : String(failure)),
    );
  }, [client]);

  useEffect(() => {
    if (open) load();
  }, [open, load, refreshKey]);

  const totals = data?.totals ?? {};
  return (
    <details className="gd" data-variant={variant} onToggle={(event) => setOpen((event.currentTarget as HTMLDetailsElement).open)}>
      <summary>{t("What Automatic Connections has done")}</summary>
      {error && (
        <p role="alert" className={variant === "mobile" ? "m-note-block err" : "alert"}>
          {t("Could not read the diagnostics:")} {error}
        </p>
      )}
      {data && (
        <>
          <p role="status" className="gd-verdict">
            <b>{data.diagnosis.code}</b>
            <span>{data.diagnosis.explanation}</span>
          </p>
          <dl className="gd-counts">
            <dt>{t("Worker")}</dt>
            <dd>{data.workerActive ? "running" : translate("not started")}</dd>
            <dt>{t("Switch")}</dt>
            <dd>{data.enabled ? translate("on") : translate("off")}</dd>
            <dt>{t("Ideas announced / received")}</dt>
            <dd>
              {n(totals, "eventsEmitted")} / {n(totals, "eventsReceived")}
              {n(totals, "eventsDroppedDisabled") > 0 ? translate(" ({p0} dropped while off)", { p0: n(totals, "eventsDroppedDisabled") }) : ""}
            </dd>
            <dt>{t("Ideas compared · candidate pairs")}</dt>
            <dd>
              {n(totals, "objectsConsidered")} · {n(totals, "candidatePairs")}
            </dd>
            <dt>{t("Proposal step (calls ok / failed)")}</dt>
            <dd>
              {n(totals, "stageAAttempted")} ({n(totals, "stageASucceeded")} / {n(totals, "stageAFailed")})
            </dd>
            <dt>{t("Checking step (calls ok / failed)")}</dt>
            <dd>
              {n(totals, "stageBAttempted")} ({n(totals, "stageBSucceeded")} / {n(totals, "stageBFailed")})
            </dd>
            <dt>{t("Invalid answers")}</dt>
            <dd>{n(totals, "contractErrors")}</dd>
            <dt>{t("Proposed · rejected · saved")}</dt>
            <dd>
              {n(totals, "proposed")} · {n(totals, "rejected")} · {n(totals, "relationsPersisted")}
            </dd>
            <dt>{t("Save failures")}</dt>
            <dd>{n(totals, "persistFailed")}</dd>
            <dt>{t("Screen updates sent")}</dt>
            <dd>{n(totals, "uiUpdatesDelivered")}</dd>
          </dl>
          {data.recentRuns.length > 0 && (
            <ul className="gd-runs" aria-label={t("Recent runs")}>
              {data.recentRuns.slice(0, 8).map((run, index) => (
                <li key={`${run.object}-${run.at}-${index}`}>
                  <code>{run.object}</code> {run.reason} · <b>{run.outcome}</b>
                  {run.detail ? ` (${run.detail})` : ""} · {run.candidates} {t("compared,")} {run.proposed} {t("proposed,")} {run.rejected} {t("rejected,")} {run.added} {t("saved")}
                </li>
              ))}
            </ul>
          )}
          <button type="button" className={variant === "mobile" ? "m-pbtn sm" : "btn"} onClick={load}>
            {t("Refresh")}
          </button>
        </>
      )}
    </details>
  );
}
