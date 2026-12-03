import type { NexusSnapshot } from "../../client/arthur-client";
import { formatClock } from "../../components/format";
import { msg, translate, useT } from "../../i18n";

type Event = NexusSnapshot["activity"][number];
type Tone = "ok" | "error" | "neutral";
export interface Step { id: string; at: string; text: string; tone: Tone }

const CHECKS: Record<string, { passed: string; failed: string }> = {
  "candidate-integrity": { passed: msg("Changes are intact"), failed: msg("Changes are not intact") },
  project: { passed: msg("Project check passed"), failed: msg("Project check did not pass") },
  "independent-review": { passed: msg("Independent review passed"), failed: msg("Independent review did not pass") },
};

type Rule = [RegExp, (match: RegExpMatchArray) => [string, Tone]];

// Nova's own timeline titles, in plain words. Anything unlisted shows only if it reports a problem.
const RULES: Rule[] = [
  [/^Controller accepted the task/, () => [translate("Nexus accepted the task"), "neutral"]],
  [/^Orchestrator plan: (\d+)/, (m) => [translate("Planned the work in {count} steps", { count: m[1]! }), "neutral"]],
  [/^Worker started/, () => [translate("Started building"), "neutral"]],
  [/^Worker succeeded/, () => [translate("Finished building"), "ok"]],
  [/^Worker /, () => [translate("Building stopped with an error"), "error"]],
  [/^Orchestrator assessment.*: continue/, () => [translate("The planner asked for more work"), "neutral"]],
  [/^Check (pass|fail): (.+)$/, (m) => {
    const passed = m[1] === "pass";
    const known = CHECKS[m[2]!];
    const text = known ? translate(passed ? known.passed : known.failed)
      : translate(passed ? "Check passed: {name}" : "Check did not pass: {name}", { name: m[2]! });
    return [text, passed ? "ok" : "error"];
  }],
  [/^Controller state: .*repair_pending/, () => [translate("Sent back for repairs"), "neutral"]],
  [/^Candidate accepted/, () => [translate("Changes accepted"), "ok"]],
  [/^Sentry QA planned: deterministic-only/, () => [translate("Sentry: automatic checks are enough"), "neutral"]],
  [/^Sentry QA run started/, () => [translate("Sentry started checking"), "neutral"]],
  [/^Sentry QA result: .*evidence accepted\)/, () => [translate("Sentry finished checking"), "ok"]],
  [/^Sentry QA result:/, () => [translate("Sentry's result could not be used"), "error"]],
  [/^QA agent (\S+): (?!completed)/, (m) => [translate("Sentry agent {name} did not finish", { name: m[1]!.replace(/^stack_|_main$/g, "") }), "error"]],
  [/^Finding \(([^)]+)\): (.+)$/, (m) => [translate("Sentry found ({severity}): {title}", { severity: m[1]!, title: m[2]! }), "error"]],
  [/^Completion complete/, () => [translate("Task completed"), "ok"]],
  [/^Controller (refused|blocked)/, () => [translate("Nexus stopped the run"), "error"]],
];

const NOISE = /^(Verification verdict|Check started|Controller state|shell-command|Command run by|QA verification concluded|Sentry run status)/;

function plain(event: Event): Step | null {
  for (const [pattern, say] of RULES) {
    const match = event.title.match(pattern);
    if (match) {
      const [text, tone] = say(match);
      return { id: event.id, at: event.at, text, tone };
    }
  }
  if (event.severity !== "error" || NOISE.test(event.title)) return null;
  return { id: event.id, at: event.at, text: event.title, tone: "error" };
}

/** The run in time order, split where Nexus sent the work back for repairs. */
export function story(activity: Event[]): Step[][] {
  const attempts: Step[][] = [[]];
  for (const event of activity) {
    const step = plain(event);
    if (!step) continue;
    if (/repair_pending/.test(event.title) && attempts.at(-1)!.length) attempts.push([]);
    attempts.at(-1)!.push(step);
  }
  return attempts.filter((steps) => steps.length);
}

const LIMITS: Record<string, string> = {
  uncachedInputTokens: msg("new input tokens"),
  cachedInputTokens: msg("cached input tokens"),
  cacheWriteTokens: msg("cache write tokens"),
  outputTokens: msg("output tokens"),
  requests: msg("model requests"),
  tokens: msg("tokens"),
};

/** A plain sentence for the reasons a person can act on; otherwise null and Nexus's own words are shown. */
export function explainReason(reason: NexusSnapshot["reason"]): string | null {
  const limit = reason?.message?.match(/\b(uncachedInputTokens|cachedInputTokens|cacheWriteTokens|outputTokens|requests|tokens)-exhausted/);
  if (limit) return translate("Nexus stopped because the task used up its limit of {limit}. Raise the limit in Nexus, then send the task again.", { limit: translate(LIMITS[limit[1]!]!) });
  if (reason?.code === "EVIDENCE_NOT_USABLE") return translate("Sentry didn't return a usable result, so Nexus can't accept the build.");
  return null;
}

export function NexusActivity({ activity }: { activity: Event[] }) {
  const t = useT();
  const attempts = story(activity);
  return (
    <section className="studio-report" aria-label={t("What happened")}>
      <h3>{t("What happened")}</h3>
      {attempts.map((steps, index) => (
        <div key={steps[0]!.id} className="studio-attempt">
          <h4>{index === 0 ? translate("First attempt") : translate("Repair {number}", { number: index })}</h4>
          <ol>
            {steps.map((step) => (
              <li key={step.id} data-tone={step.tone}>
                <span className="studio-step-mark" aria-hidden="true">{step.tone === "ok" ? "✓" : step.tone === "error" ? "✕" : "•"}</span>
                <span>{step.text}</span>
                <time dateTime={step.at}>{formatClock(step.at)}</time>
              </li>
            ))}
          </ol>
        </div>
      ))}
      <details className="studio-log">
        <summary>{t("Technical log")}</summary>
        <ol>{activity.map((event) => <li key={event.id} data-severity={event.severity}>{event.title}</li>)}</ol>
      </details>
    </section>
  );
}
