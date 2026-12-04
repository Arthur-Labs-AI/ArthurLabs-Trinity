import { useEffect, useState } from "react";
import { NEXUS_SENTRY_AGENTS, type ArthurClient, type NexusConfig, type NexusRequest, type NexusSnapshot, type NexusStudioState } from "../../client/arthur-client";
import { Icon, type IconName } from "../../components/icons";
import { useArthurClient } from "../../hooks/use-arthur-client";
import { useProjects } from "../projects/projects-context";
import { explainReason, NexusActivity } from "./NexusActivity";
import "./studio.css";
import { useT, translate, msg, lazyMessages } from "../../i18n";

const FINAL = new Set(["accepted", "finished-open", "rejected", "failed", "integrity-error"]);
const WAITING = new Set(["waiting-operator", "held", "blocked", "task-accepted"]);

const PHASE: Record<string, string> = lazyMessages({
  running: msg("Nexus is working"),
  idle: msg("Waiting in queue"),
  accepted: msg("Ready to deliver"),
  rejected: msg("Rejected by Nexus"),
  failed: msg("Run failed"),
  "integrity-error": msg("Nexus found an integrity problem"),
  "waiting-operator": msg("Your input is needed"),
  held: msg("On hold"),
  blocked: msg("Waiting to proceed"),
  "task-accepted": msg("Built and ready to finalize"),
  "finished-open": msg("Finished with open issues"),
});

/** Findings Nexus left open when it accepted the feature. */
const residualOf = (view: NexusSnapshot | null) => (view?.phase === "accepted" ? view.residualFindings ?? [] : []);
const knownFindings = (count: number) =>
  `${translate("Done, with")} ${count} ${count === 1 ? translate("known finding") : translate("known findings")}`;

/** Finalizing ran and the feature is still open: something required could not be verified. */
const leftOpen = (view: NexusSnapshot | null) => view?.phase === "task-accepted" && !!view.finalizations;

const openOf = (view: NexusSnapshot) =>
  view.findings.filter((finding) => !finding.state?.startsWith("resolved") && finding.state !== "acknowledged");

/** Only a used-up Sentry limit keeps Nexus waiting, and every required item is verified. */
function heldAtLimit(view: NexusSnapshot) {
  const counts = view.completion?.counts;
  const codes = view.gate?.codes ?? [];
  if (view.phase !== "waiting-operator" || view.driverActive || view.gate?.findings.length) return false;
  if (!counts?.required || counts.verified !== counts.required) return false;
  return codes.length > 0 && codes.every((code) => /-(limit|budget)$/.test(code));
}

/**
 * The findings left on a build that is shown as ready: everything required is verified and Nexus
 * either ended the feature with them open or only its used-up Sentry limit holds it. High, critical
 * and unrated findings never count as ready.
 */
function readyOpen(view: NexusSnapshot | null) {
  if (!view) return [];
  const verified = view.phase === "finished-open" ? view.finished?.planVerified : heldAtLimit(view);
  if (!verified) return [];
  const open = openOf(view);
  return open.every((finding) => ["info", "low", "medium"].includes(finding.severity)) ? open : [];
}

/** The findings to list and offer a fixing run for, whether or not the build counts as ready. */
const leftFindings = (view: NexusSnapshot | null) => (view?.phase === "finished-open" ? openOf(view) : readyOpen(view));

function leftText(view: NexusSnapshot) {
  if (view.phase !== "finished-open") {
    return translate("Every required item is verified. Nexus has not formally accepted the feature: its repair limit ran out and these Sentry findings are still open.");
  }
  if (readyOpen(view).length) return translate("Every required item is verified. Nexus finished the feature without accepting it: these Sentry findings are still open.");
  return view.finished?.planVerified
    ? translate("Nexus finished the feature without accepting it. A high or unrated finding is still open, so check these before using the build.")
    : translate("Nexus finished the feature without verifying every required item. These findings are still open.");
}
const readyWithOpen = (count: number) =>
  `${translate("Ready, with")} ${count} ${count === 1 ? translate("open finding") : translate("open findings")}`;

/** Nothing is running: finished, or waiting for a person. */
const isSettled = (view: NexusSnapshot) => FINAL.has(view.phase) || (!view.driverActive && WAITING.has(view.phase));
const label = (value?: string) => value?.replace(/[_-]/g, " ") ?? translate("Not reported");
const phaseName = (phase: string) => PHASE[phase] ?? label(phase);

type StageState = "waiting" | "active" | "done" | "attention";

function SentryNode({ qa, checking }: {
  qa?: NexusSnapshot["qa"];
  checking: boolean;
}) {
  const t = useT();
  return (
    <div className="studio-sentry-node" data-split={checking} role="group" aria-label={t("Sentry agents")}>
      <span className="studio-stage-symbol studio-sentry-core" aria-hidden="true"><Icon name="check" /></span>
      <svg className="studio-sentry-routes" viewBox="0 0 200 128" preserveAspectRatio="none" aria-hidden="true">
        {NEXUS_SENTRY_AGENTS.map((agent, index) => {
          const row = 16 + index * 32;
          const route = `M 0 64 C 38 64 28 ${row} 68 ${row} H 132 C 172 ${row} 162 64 200 64`;
          return (
            <g key={agent.id}>
              <path d={route} vectorEffect="non-scaling-stroke" />
              {qa?.agents.includes(agent.id) && (
                <path className="studio-sentry-signal" d={route} vectorEffect="non-scaling-stroke" />
              )}
            </g>
          );
        })}
      </svg>
      <ul className="studio-sentry-split" aria-label={t("Agent assignments")} aria-hidden={!checking}>
        {NEXUS_SENTRY_AGENTS.map((agent) => {
          const assigned = qa?.agents.includes(agent.id);
          const assignment = assigned ? translate("Assigned") : qa?.agents.length ? translate("Not selected") : translate("Assignment pending");
          return (
            <li key={agent.id} data-assigned={assigned === true} title={`${agent.name} · ${assignment}`}>
              <span className="studio-agent-name">{agent.name}</span>
              <span className="studio-agent-assignment">{assignment}</span>
            </li>
          );
        })}
      </ul>
    </div>
  );
}

function Workflow({ view, submitted, submitting, brief }: {
  view: NexusSnapshot | null;
  submitted: boolean;
  submitting: boolean;
  brief?: string;
}) {
  const t = useT();
  const phase = view?.phase;
  const qa = view?.qa;
  const repairing = qa?.state === "repairing";
  const checking = qa?.state === "running";
  const clean = qa?.state === "passed" || qa?.state === "not-required";
  const complete = phase === "accepted";
  const stopped = Boolean(view && isSettled(view) && !complete && phase !== "task-accepted");
  const built = Boolean((qa && qa.state !== "none") || complete || phase === "task-accepted");
  const attempts = qa?.repairs ?? 0;
  const findings = view?.findings.length ?? 0;
  const buildState = repairing ? "active" : built ? "done" : stopped ? "attention" : view ? "active" : "waiting";
  const qaState = checking ? "active" : clean ? "done" : qa && qa.state !== "none" && !repairing ? "attention" : "waiting";
  const nodes: { id: string; icon: IconName; name: string; detail: string; state: StageState }[] = [
    { id: "brief", icon: "list", name: translate("Project brief"),
      detail: submitting ? translate("Sending to Nexus") : submitted ? translate("Sent to Nexus") : brief ? translate("Markdown ready") : translate("Select a Markdown file"),
      state: submitting ? "active" : submitted ? "done" : "waiting" },
    { id: "build", icon: "wand", name: translate("Nexus build"),
      detail: repairing ? translate("Fixing Sentry findings") : built ? translate("Build finished") : phase ? phaseName(phase) : translate("Waiting for brief"),
      state: buildState },
    { id: "qa", icon: "check", name: translate("Sentry QA"),
      detail: checking ? translate("Sentry is checking the workspace")
        : findings ? `${findings} ${findings === 1 ? translate("finding") : translate("findings")}`
          : qa?.state === "passed" ? translate("0 findings") : qa?.state === "not-required" ? translate("Not required for this change")
            : qa?.state === "unavailable" ? translate("No usable Sentry result") : translate("Waiting for build"),
      state: qaState },
    { id: "result", icon: "arrow", name: translate("Result"),
      detail: complete ? residualOf(view).length ? knownFindings(residualOf(view).length) : translate("Verified delivery") : readyOpen(view).length ? readyWithOpen(readyOpen(view).length) : leftOpen(view) ? translate("Not fully verified") : phase === "task-accepted" ? translate("Waiting to be finalized")
        : stopped && phase ? phaseName(phase) : translate("Waiting for Sentry"),
      state: complete || readyOpen(view).length ? "done" : stopped || leftOpen(view) ? "attention" : "waiting" },
  ];

  return (
    <section className="studio-flow" aria-label={t("Project workflow")} data-repairing={repairing} data-sentry-active={checking}>
      <ol className="studio-stages" aria-label={t("Run stages")}>
        {nodes.map((node, index) => (
          <li key={node.id} data-stage={node.id} data-state={node.state}
            data-next={nodes[index + 1]?.state} aria-current={node.state === "active" ? "step" : undefined}>
            {node.id === "qa" ? <SentryNode qa={qa} checking={checking} />
              : <span className="studio-stage-symbol" aria-hidden="true"><Icon name={node.icon} /></span>}
            <strong>{node.name}</strong>
            <span className="studio-stage-detail">
              {node.detail}
            </span>
          </li>
        ))}
      </ol>
      <div className="studio-loop" data-active={repairing}>
        <div className="studio-loop-label">
          <Icon name="retry" small />
          <span>{repairing ? translate("Repair in progress") : attempts ? translate("Repair and recheck") : clean ? translate("No repairs needed") : translate("Repair and recheck if needed")}</span>
          {attempts > 0 && <span className="studio-loop-count">{attempts}</span>}
        </div>
      </div>
    </section>
  );
}

function Setup({ initial, latestExport, busy, onSubmit }: {
  initial: NexusConfig;
  latestExport: string | null;
  busy: boolean;
  onSubmit: (config: NexusConfig) => void;
}) {
  const t = useT();
  const [config, setConfig] = useState({ ...initial, promptPath: latestExport ?? initial.promptPath });
  const pathInput = (key: keyof NexusConfig, title: string, placeholder?: string) => (
    <label>
      <span>{title}</span>
      <input required value={config[key]} placeholder={placeholder} spellCheck={false}
        onChange={(event) => setConfig({ ...config, [key]: event.target.value })} />
    </label>
  );

  return (
    <form className="studio-setup" onSubmit={(event) => {
      event.preventDefault();
      onSubmit(config);
    }}>
      <h2>{t("Send a task")}</h2>
      <p>{t("Arthur creates a folder for this project and initializes Git before sending the brief to Nexus.")}</p>
      <fieldset disabled={busy}>
        {pathInput("promptPath", translate("Master Markdown"), "/absolute/path/to/project-master.md")}
        {pathInput("projectsRoot", translate("Projects folder"), "~/Projects")}
        <details>
          <summary>{t("Nexus installation")}</summary>
          {pathInput("nodePath", translate("Node executable"))}
          {pathInput("cliPath", translate("Nexus CLI script"))}
        </details>
        <button type="submit" className="btn primary">{busy ? translate("Submitting…") : translate("Send to Nexus")}</button>
      </fieldset>
    </form>
  );
}

function Dashboard({ projectId, projectName, nexus }: {
  projectId: string;
  projectName: string;
  nexus: NonNullable<ArthurClient["nexusStudio"]>;
}) {
  const t = useT();
  const [data, setData] = useState<NexusStudioState | null>(null);
  const [pending, setPending] = useState<NexusRequest["kind"] | null>(null);
  const [error, setError] = useState("");
  const [pollError, setPollError] = useState("");
  const [loadAttempt, setLoadAttempt] = useState(0);
  const run = data?.run;
  const view = run?.snapshot ?? null;
  const workspaceMissing = run?.workspaceMissing === true;
  const settled = !!run?.rejected || !!(view && isSettled(view));
  const following = Boolean(run?.featureId && !settled && !workspaceMissing);
  const headline = workspaceMissing ? translate("Workspace missing") : pending === "submit" ? translate("Sending the brief")
    : view?.qa.state === "repairing" ? translate("Nexus is repairing findings")
      : view?.qa.state === "running" ? translate("Sentry is reviewing the build")
        : residualOf(view).length ? knownFindings(residualOf(view).length)
          : readyOpen(view).length ? readyWithOpen(readyOpen(view).length)
            : leftOpen(view) ? translate("Built, but not fully verified")
              : view ? phaseName(view.phase)
                : run ? run.rejected ? translate("Submission rejected") : run.featureId ? translate("Recovering task status") : translate("Submission needs retry")
                  : translate("Ready to build");

  useEffect(() => {
    let mounted = true;
    nexus(projectId, { kind: "load" }).then(
      (next) => { if (mounted) setData(next); },
      (failure: unknown) => { if (mounted) setError(failure instanceof Error ? failure.message : translate("Couldn't load Studio.")); },
    );
    return () => { mounted = false; };
  }, [nexus, projectId, loadAttempt]);

  useEffect(() => {
    if (!following || pending) return;
    let stopped = false;
    let timer: ReturnType<typeof setTimeout>;
    async function poll() {
      try {
        const next = await nexus(projectId, { kind: "refresh" });
        if (stopped) return;
        setData(next);
        setPollError("");
        if (next.run?.snapshot && isSettled(next.run.snapshot)) return;
      } catch (failure) {
        if (stopped) return;
        setPollError(failure instanceof Error ? failure.message : translate("Couldn't refresh Nexus status."));
      }
      timer = setTimeout(() => void poll(), 2500);
    }
    timer = setTimeout(() => void poll(), 250);
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, [following, nexus, pending, projectId]);

  async function perform(request: NexusRequest) {
    if (pending) return;
    setPending(request.kind);
    setError("");
    try {
      setData(await nexus(projectId, request));
      setPollError("");
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : translate("Couldn't complete the Nexus operation."));
      // A lost submit response may still have created a durable, retryable run.
      if (request.kind === "submit") {
        const saved = await nexus(projectId, { kind: "load" }).catch(() => null);
        if (saved) setData(saved);
      }
    } finally {
      setPending(null);
    }
  }

  return (
    <div className="studio">
      <header className="studio-header">
        <div><h1>{t("Arthur Trinity")}</h1><p className="studio-project">{projectName}</p></div>
        <span className="studio-mode">{t("Nexus Nova")}</span>
      </header>
      <div className="studio-board">
        <div className="studio-board-top">
          <h2 role="status">{headline}</h2>
          {!!view?.findings.length && (
            <div className="studio-score"><strong>{view.findings.length}</strong><span>{t("Sentry findings")}</span></div>
          )}
        </div>
        <Workflow view={workspaceMissing ? null : view} submitted={!!run?.featureId && !workspaceMissing}
          submitting={pending === "submit"} brief={data?.latestExport ?? run?.config.promptPath} />
      </div>
      {(error || pollError || run?.error) && <p className="studio-error" role="alert">{error || pollError || run?.error}</p>}
      {!data && (
        error ? <button className="btn" onClick={() => { setError(""); setLoadAttempt(loadAttempt + 1); }}>{t("Reload Studio")}</button>
          : <p role="status">{t("Loading Studio…")}</p>
      )}

      {run && (
        <section className="studio-run" aria-labelledby="studio-run-heading">
          <div className="studio-run-heading">
            <div>
              <h2 id="studio-run-heading">{t("Run details")}</h2>
            </div>
            <div className="studio-actions">
              {run.featureId ? (
                <>
                  <button type="button" className="btn" disabled={!!pending} onClick={() => void perform({ kind: pollError && !settled ? "retry" : "refresh" })}>
                    {pollError && !settled ? translate("Reconnect") : translate("Refresh status")}
                  </button>
                  {!workspaceMissing && (view?.phase === "held" || view?.phase === "blocked") && (
                    <button type="button" className="btn" disabled={!!pending} onClick={() => void perform({ kind: "resume" })}>{t("Resume")}</button>
                  )}
                  {!workspaceMissing && !settled && (
                    <button type="button" className="btn" disabled={!!pending} onClick={() => void perform({ kind: "cancel" })}>{t("Cancel run")}</button>
                  )}
                </>
              ) : !run.rejected && <button type="button" className="btn" disabled={!!pending} onClick={() => void perform({ kind: "retry" })}>{t("Retry submission")}</button>}
            </div>
          </div>

          {!workspaceMissing && view && view.phase !== "accepted" && view.reason?.message && (
            explainReason(view.reason) ? (
              <div className="studio-reason">
                <p>{explainReason(view.reason)}</p>
                <details><summary>{t("Technical details")}</summary><p>{view.reason.message}</p></details>
              </div>
            ) : <p>{view.reason.message}</p>
          )}

          <dl className="studio-meta">
            <div><dt>{t("Workspace")}</dt><dd>{run.config.workspace}</dd></div>
            {run.featureId && <div><dt>{t("Feature")}</dt><dd>{run.featureId}</dd></div>}
          </dl>

          {!workspaceMissing && view?.phase === "task-accepted" && (
            <div className="studio-operator">
              <p>{view.finalizations
                ? translate("Finalizing already ran and Nexus still couldn't verify every required item. Running it again uses your model budget and may end the same way.")
                : translate("Finalizing runs the last Sentry check on the whole feature and uses your model budget.")}</p>
              <div className="studio-actions">
                <button type="button" className="btn primary" disabled={!!pending} onClick={() => void perform({ kind: "finalize" })}>{t("Finalize feature")}</button>
              </div>
            </div>
          )}

          {!workspaceMissing && view && leftFindings(view).length > 0 && (
            <section className="studio-report" aria-label={t("Open findings")}>
              <h3>{t("Open findings")}</h3>
              <p>{leftText(view)}</p>
              <ul>{leftFindings(view).map((finding, index) => <li key={index}><span className="studio-severity">{finding.severity}</span> {finding.title}</li>)}</ul>
            </section>
          )}

          {!workspaceMissing && view && (leftFindings(view).length > 0 || residualOf(view).length > 0) && (
            <div className="studio-operator">
              <p>{t("A new run in the same folder can fix them. It uses your model budget.")}</p>
              <div className="studio-actions">
                <button type="button" className="btn primary" disabled={!!pending} onClick={() => void perform({ kind: "repair" })}>{t("Fix in a new run")}</button>
              </div>
            </div>
          )}

          {!workspaceMissing && view?.gate && !readyOpen(view).length && (
            <div className="studio-operator">
              <strong>{t("Waiting for your decision")}</strong>
              <ul>{view.gate.findings.map((finding, index) => <li key={index}>{finding.title}</li>)}</ul>
              <p>{view.gate.expired ? translate("This review expired. Open it again in the Nexus app.") : translate("Decide these in the Nexus app, then refresh.")}</p>
            </div>
          )}

          {!workspaceMissing && residualOf(view).length > 0 && (
            <section className="studio-report" aria-label={t("Known findings left open")}>
              <h3>{t("Known findings left open")}</h3>
              <p>{t("Nexus accepted the build under its policy for minor findings. These are not fixed.")}</p>
              <ul>{residualOf(view).map((finding, index) => <li key={index}><span className="studio-severity">{finding.severity}</span> {finding.title}</li>)}</ul>
            </section>
          )}

          {!!view?.findings.length && !view.gate && (
            <section className="studio-report" aria-label={t("Sentry QA report")}>
              <h3>{t("Sentry findings")}</h3>
              <ul>{view.findings.map((finding, index) => <li key={index}><span className="studio-severity">{finding.severity}</span> {finding.title}</li>)}</ul>
            </section>
          )}

          {!!view?.activity.length && <NexusActivity activity={view.activity} />}

          {settled && !run.rejected && !workspaceMissing && <p>{t("Open the Git workspace to inspect the output.")}</p>}
        </section>
      )}

      {data && (!run || settled || workspaceMissing) && (
        <Setup key={run?.id ?? "new"} initial={data.defaults} latestExport={data.latestExport}
          busy={!!pending} onSubmit={(config) => void perform({ kind: "submit", config })} />
      )}
    </div>
  );
}

export function NexusStudio() {
  const { nexusStudio } = useArthurClient();
  const { active } = useProjects();
  if (!active || !nexusStudio) return null;
  return <Dashboard key={active.id} projectId={active.id} projectName={active.name} nexus={nexusStudio} />;
}
