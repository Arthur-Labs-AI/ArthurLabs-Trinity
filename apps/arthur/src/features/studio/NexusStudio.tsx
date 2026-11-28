import { useEffect, useState } from "react";
import { NEXUS_SENTRY_AGENTS, type ArthurClient, type NexusConfig, type NexusRequest, type NexusSnapshot, type NexusStudioState } from "../../client/arthur-client";
import { Icon, type IconName } from "../../components/icons";
import { useArthurClient } from "../../hooks/use-arthur-client";
import { useProjects } from "../projects/projects-context";
import "./studio.css";
import { useT, translate, msg, lazyMessages } from "../../i18n";

const FINAL = new Set(["completed", "failed", "cancelled", "interrupted"]);

const STATUS: Record<string, string> = lazyMessages({
  accepted: msg("Accepted"),
  queued: msg("Waiting in queue"),
  running: msg("Nexus is working"),
  verifying: msg("Verification in progress"),
  reviewing: msg("Review in progress"),
  awaiting_operator: msg("Your input is needed"),
  blocked: msg("Waiting to proceed"),
  cancelling: msg("Cancellation requested"),
  completed: msg("Run completed"),
  failed: msg("Run failed"),
  cancelled: msg("Run cancelled"),
  interrupted: msg("Run interrupted"),
});

const label = (value?: string) => value?.replace(/[_-]/g, " ") ?? translate("Not reported");

type StageState = "waiting" | "active" | "done" | "attention";

function SentryNode({ qa, checking }: {
  qa?: NexusSnapshot["sentryQa"];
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
              {qa?.agentIds?.includes(agent.id) && (
                <path className="studio-sentry-signal" d={route} vectorEffect="non-scaling-stroke" />
              )}
            </g>
          );
        })}
      </svg>
      <ul className="studio-sentry-split" aria-label={t("Agent assignments")} aria-hidden={!checking}>
        {NEXUS_SENTRY_AGENTS.map((agent) => {
          const assigned = qa?.agentIds?.includes(agent.id);
          const assignment = assigned ? translate("Assigned") : qa?.agentIds ? translate("Not selected") : translate("Assignment pending");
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
  const status = view?.status;
  const qa = view?.sentryQa;
  const repairing = qa?.status === "repairing" || view?.statusReason === "sentry-repair-running";
  const checking = qa?.status === "running" || view?.statusReason === "sentry-qa-running";
  const clean = qa?.status === "completed" && qa.findings === 0;
  const complete = status === "completed";
  const built = Boolean(qa || view?.turn?.reason === "completed" || complete);
  const attempts = qa?.repairAttempts ?? 0;
  const buildState = repairing ? "active" : built ? "done"
    : status === "running" ? "active" : status === "failed" || status === "awaiting_operator" ? "attention" : "waiting";
  const qaState = checking ? "active" : clean ? "done" : qa ? "attention" : "waiting";
  const nodes: { id: string; icon: IconName; name: string; detail: string; state: StageState }[] = [
    { id: "brief", icon: "list", name: translate("Project brief"),
      detail: submitting ? translate("Sending to Nexus") : submitted ? translate("Sent to Nexus") : brief ? translate("Markdown ready") : translate("Select a Markdown file"),
      state: submitting ? "active" : submitted ? "done" : "waiting" },
    { id: "build", icon: "wand", name: translate("Nexus build"),
      detail: repairing ? translate("Fixing Sentry findings") : built ? translate("Build finished") : status ? STATUS[status] ?? label(status) : translate("Waiting for brief"),
      state: buildState },
    { id: "qa", icon: "check", name: translate("Sentry QA"),
      detail: checking ? translate("Sentry is checking the workspace") : clean ? translate("0 findings") : qa?.findings !== undefined
        ? `${qa.findings} ${qa.findings === 1 ? translate("finding") : translate("findings")}` : qa ? label(qa.status) : translate("Waiting for build"),
      state: qaState },
    { id: "result", icon: "arrow", name: translate("Result"),
      detail: complete ? translate("Verified delivery") : status && FINAL.has(status) ? STATUS[status] ?? label(status) : translate("Waiting for Sentry"),
      state: complete ? "done" : status && FINAL.has(status) ? "attention" : "waiting" },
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
              {node.id === "qa" && checking && qa?.agentProgress && (
                <span className="studio-agent-progress">{qa.agentProgress.active} {t("active ·")} {qa.agentProgress.completed} {t("finished")}</span>
              )}
            </span>
          </li>
        ))}
      </ol>
      <div className="studio-loop" data-active={repairing}>
        <div className="studio-loop-label">
          <Icon name="retry" small />
          <span>{repairing ? translate("Repair in progress") : attempts ? translate("Repair and recheck") : clean ? translate("No repairs needed") : translate("Repair and recheck if needed")}</span>
          {attempts > 0 && <span className="studio-loop-count">{attempts} / 2</span>}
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
  const terminal = !!run?.rejected || FINAL.has(view?.status ?? "");
  const following = Boolean(run?.taskId && !terminal && !workspaceMissing);
  const reply = view?.summary ?? view?.reply?.text;
  const complete = view?.status === "completed" && !workspaceMissing;
  const headline = workspaceMissing ? translate("Workspace missing") : pending === "submit" ? translate("Sending the brief")
    : view?.statusReason === "sentry-repair-running" ? translate("Nexus is repairing findings")
      : view?.sentryQa?.status === "running" ? translate("Sentry is reviewing the build")
        : complete ? translate("Ready to deliver") : view ? STATUS[view.status] ?? label(view.status)
          : run ? run.rejected ? translate("Submission rejected") : run.taskId ? translate("Recovering task status") : translate("Submission needs retry")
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
        if (FINAL.has(next.run?.snapshot?.status ?? "")) return;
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
        <span className="studio-mode">{t("Engineering v2")}</span>
      </header>
      <div className="studio-board">
        <div className="studio-board-top">
          <h2 role="status">{headline}</h2>
          {view?.sentryQa?.findings !== undefined && (
            <div className="studio-score"><strong>{view.sentryQa.findings}</strong><span>{t("Sentry findings")}</span></div>
          )}
        </div>
        <Workflow view={workspaceMissing ? null : view} submitted={!!run?.taskId && !workspaceMissing}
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
              {!workspaceMissing && view?.statusReason && view.statusReason !== "sentry-repair-running"
                && view.statusReason !== "sentry-qa-running" && <p>{view.statusReason === "turn-completed-awaiting-verification"
                ? translate("Nexus finished its turn and is waiting for verification.")
                : label(view.statusReason)}</p>}
            </div>
            <div className="studio-actions">
              {run.taskId ? (
                <>
                  <button type="button" className="btn" disabled={!!pending} onClick={() => void perform({ kind: pollError && !terminal ? "retry" : "refresh" })}>
                    {pollError && !terminal ? translate("Reconnect") : translate("Refresh status")}
                  </button>
                  {!workspaceMissing && !terminal && view?.status !== "cancelling" && (
                    <button type="button" className="btn" disabled={!!pending} onClick={() => void perform({ kind: "cancel" })}>{t("Cancel run")}</button>
                  )}
                </>
              ) : !run.rejected && <button type="button" className="btn" disabled={!!pending} onClick={() => void perform({ kind: "retry" })}>{t("Retry submission")}</button>}
            </div>
          </div>

          <dl className="studio-meta">
            <div><dt>{t("Workspace")}</dt><dd>{run.config.workspace}</dd></div>
            {run.taskId && <div><dt>{t("Task")}</dt><dd>{run.taskId}</dd></div>}
            {view?.review?.required && <div><dt>{t("Review")}</dt><dd>{label(view.review.state)}</dd></div>}
          </dl>

          {!workspaceMissing && view?.operatorActions?.map((action) => (
            <div key={action.id} className="studio-operator">
              <strong>{action.label}</strong>
              <div className="studio-actions">{action.choices.map((choice) => (
                <button key={choice.id} className="btn" type="button" disabled={!!pending} onClick={() => void perform({
                  kind: "respond", actionId: action.id, revision: action.revision, choiceId: choice.id,
                })}>{choice.label}</button>
              ))}</div>
            </div>
          ))}

          {view?.sentryQa && (
            <section className="studio-report" aria-label={t("Sentry QA report")}>
              <h3>{t("Sentry QA")}</h3>
              <dl className="studio-meta">
                <div><dt>{t("Status")}</dt><dd>{label(view.sentryQa.status)}</dd></div>
                {view.sentryQa.findings !== undefined && <div><dt>{t("Findings")}</dt><dd>{view.sentryQa.findings}</dd></div>}
                {view.sentryQa.runId && <div><dt>{t("Run")}</dt><dd>{view.sentryQa.runId}</dd></div>}
                {view.sentryQa.reportPath && <div><dt>{t("Report")}</dt><dd>{view.sentryQa.reportPath}</dd></div>}
              </dl>
              {view.sentryQa.error && <p>{view.sentryQa.error}</p>}
            </section>
          )}

          {(reply || view?.turn?.error?.message || terminal) && (
            <section className="studio-report" aria-label={t("Nexus result")}>
              <h3>{workspaceMissing ? translate("Saved Nexus reply") : view?.status === "completed" ? translate("Final result") : terminal ? translate("Run result") : translate("Latest Nexus reply")}</h3>
              {view?.turn?.error?.message && <p>{view.turn.error.message}</p>}
              {reply ? <pre>{reply}</pre> : <p>{t("Open the Git workspace to inspect the output.")}</p>}
            </section>
          )}
        </section>
      )}

      {data && (!run || terminal || workspaceMissing) && (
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
