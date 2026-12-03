import { useArthurClient } from "../../hooks/use-arthur-client";
import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import type { Capture, KnowledgeObject } from "@arthur/contracts";
import { useNavigation } from "../../app/navigation";
import { isMod } from "../../app/shortcuts";
import { Icon, KIND_LABELS, KindGlyph, SOURCE_LABELS, SourceIcon } from "../../components/icons";
import { Margin } from "../../components/Margin";
import { dayLabel, formatMoment, relativeAge } from "../../components/format";
import { useVoiceAvailable } from "../setup/ai-config-context";
import { AiOffNotice } from "../setup/AiOffNotice";
import { ReviewNotice, heldMessage } from "../review/ReviewNotice";
import { useReview } from "../review/review-context";
import { useCaptures } from "../capture/captures-context";
import { isVoiceBusy, type VoiceFailure } from "../capture/use-captures";
import { useRelationIndex } from "../graph/relation-index";
import { useKnowledge } from "../knowledge/knowledge-context";
import type { OrganizeJob } from "../knowledge/use-knowledge";
import { useLineageSummaries } from "../lineage/lineage-summaries";
import { useProjects } from "../projects/projects-context";
import { AskEntry } from "../recall/MobileAsk";
import { MobileBrand, SettingsButton } from "./MobileApp";
import { useMobileNav } from "./mobile-nav";
import { useT, translate } from "../../i18n";

/** How many recent captures Home lists. The rest are one tap away in Ideas. */
const RECENT = 8;

const excerpt = (text: string, max = 160): string => {
  const chars = [...text.replace(/\s+/g, " ").trim()];
  return chars.length > max ? `${chars.slice(0, max).join("")}…` : chars.join("");
};

/**
 * A retryable failure can keep audio in app-private cache. Other failures offer a new recording or typing.
 */
function describe(failure: VoiceFailure): { title: string; body: string; canRecord: boolean } {
  switch (failure.code) {
    case "microphone_permission_denied":
      return { title: translate("Microphone is off"), body: translate("{message} You can still type your thought.", { message: failure.message }), canRecord: false };
    case "recording_interrupted":
      return { title: translate("Recording stopped"), body: failure.message, canRecord: true };
    case "empty_transcript":
      return { title: translate("No speech recognised"), body: failure.message, canRecord: true };
    case "stt_retryable":
      // The native message names the cause and says the recording is kept, and for how long.
      return { title: translate("Couldn’t transcribe yet"), body: failure.message, canRecord: false };
    case "no_retained_recording":
      return { title: translate("That recording is gone"), body: failure.message, canRecord: true };
    case "stt_on_device":
      return { title: translate("Couldn’t transcribe"), body: failure.message, canRecord: true };
    case "stt_failed":
    case "stt_not_configured":
      return { title: translate("Couldn’t transcribe"), body: translate("{message} The recording isn’t kept, so say it again or type it.", { message: failure.message }), canRecord: failure.code === "stt_failed" };
    case "voice_unavailable":
      return { title: translate("Voice isn’t available here"), body: failure.message, canRecord: false };
    default:
      return { title: translate("Couldn’t save the recording"), body: failure.message, canRecord: true };
  }
}

function VoiceFailureCard({
  failure,
  onRecord,
  onType,
  onDismiss,
  onRetry,
  onDiscard,
  onOpenSettings,
  voiceAvailable,
}: {
  failure: VoiceFailure;
  onRecord: () => void;
  onType: () => void;
  onDismiss: () => void;
  onRetry: () => void;
  onDiscard: () => void;
  /** Present only when the system will no longer ask, so the app's settings are the only way back. */
  onOpenSettings?: (() => void) | undefined;
  voiceAvailable: boolean;
}) {
  const t = useT();
  const view = describe(failure);
  const retryable = failure.code === "stt_retryable";
  const warm = failure.code === "microphone_permission_denied" || retryable;
  return (
    <div className={warm ? "m-note-block" : "m-note-block err"} role="alert" data-code={failure.code}>
      <Icon name="warn" />
      <div className="m-note-main">
        <b>{view.title}</b>
        {view.body}
        <div className="m-row-acts">
          {retryable && (
            <>
              <button type="button" className="m-pbtn sm primary" onClick={onRetry}>
                <Icon name="retry" small />
                {t("Retry transcription")}
              </button>
              <button type="button" className="m-pbtn sm" onClick={onDiscard}>
                {t("Discard recording")}
              </button>
            </>
          )}
          {onOpenSettings && (
            <button type="button" className="m-pbtn sm primary" onClick={onOpenSettings}>
              {t("Open settings")}
            </button>
          )}
          {voiceAvailable && view.canRecord && (
            <button type="button" className="m-pbtn sm" onClick={onRecord}>
              <Icon name="mic" />
              {t("Record again")}
            </button>
          )}
          {!retryable && (
            <button type="button" className={warm && !onOpenSettings ? "m-pbtn sm primary" : "m-pbtn sm"} onClick={onType}>
              {t("Type instead")}
            </button>
          )}
          {!retryable && (
            <button type="button" className="m-pbtn sm ghost" onClick={onDismiss}>
              {t("Dismiss")}
            </button>
          )}
        </div>
      </div>
    </div>
  );
}

/** Variant C, the Speak page: a notebook page with Speak as the primary action and typing as the quiet alternative. */
function SpeakPage() {
  const t = useT();
  const captureOnly = useArthurClient().kind === "mobile";
  const { saving, save, voiceState, startVoice } = useCaptures();
  const { typing, setTyping } = useMobileNav();
  const [draft, setDraft] = useState("");
  const input = useRef<HTMLTextAreaElement>(null);
  const voice = useVoiceAvailable();
  const writing = typing || !voice;

  useEffect(() => {
    if (typing) input.current?.focus();
  }, [typing]);

  async function submit() {
    if (draft.trim().length === 0 || saving) return;
    if (await save(draft)) {
      setDraft("");
      setTyping(false);
    }
  }
  function onKeyDown(event: KeyboardEvent<HTMLTextAreaElement>) {
    if (event.key === "Enter" && isMod(event)) {
      event.preventDefault();
      void submit();
    }
  }

  if (voiceState === "transcribing") {
    return (
      <div className="m-page-card" role="status" aria-live="polite">
        <div className="m-status-line">
          <span className="skel m-dot" />
          <b>{t("Transcribing…")}</b>
        </div>
        <div className="m-skels">
          <div className="skel" style={{ width: "92%" }} />
          <div className="skel" style={{ width: "78%" }} />
          <div className="skel" style={{ width: "54%" }} />
        </div>
        <p className="m-fine-left">{t("Arthur is turning your recording into text. The audio is deleted after transcription unless a retry is available.")}</p>
      </div>
    );
  }

  if (writing) {
    return (
      <form
        className={typing ? "m-page-card writing" : "m-page-card"}
        aria-label={t("Capture a thought")}
        onSubmit={(event) => {
          event.preventDefault();
          void submit();
        }}
      >
        <label htmlFor="m-capture-input" className="visually-hidden">
          {t("Thought")}
        </label>
        <textarea ref={input} id="m-capture-input" className="m-ruled" rows={3} placeholder={t("Capture a thought…")} value={draft} onChange={(event) => setDraft(event.target.value)} onKeyDown={onKeyDown} enterKeyHint="enter" />
        {/* data-hold-layout: pressing an action closes the keyboard; the page must not move under the finger (see use-viewport). */}
        <div className="m-acts" data-hold-layout onMouseDown={(event) => event.preventDefault()}>
          {voice && typing && (
            <button type="button" className="m-pbtn ghost" onClick={() => setTyping(false)}>
              {t("Cancel")}
            </button>
          )}
          {voice && (
            <button type="button" className="m-micbtn" aria-label={t("Speak instead")} disabled={isVoiceBusy(voiceState)} onClick={() => { setTyping(false); void startVoice(); }}>
              <Icon name="mic" />
            </button>
          )}
          <span className="m-spacer" />
          <button type="submit" className="m-pbtn primary" disabled={saving || draft.trim().length === 0}>
            {saving ? translate("Saving…") : translate("Capture")}
          </button>
        </div>
        <p className="m-fine-left">{captureOnly ? t("Saved on this device. Sync with your computer to organize it.") : t("Saved first. Arthur organizes it after.")}</p>
      </form>
    );
  }

  return (
    <div className="m-page-card">
      <button type="button" className="m-rules" onClick={() => setTyping(true)}>
        {t("Capture a thought…")}
      </button>
      <div className="m-acts">
        <button type="button" className="m-speak" onClick={() => void startVoice()} disabled={isVoiceBusy(voiceState)}>
          <Icon name="mic" />
          {t("Speak")}
        </button>
        <button type="button" className="m-kbbtn" aria-label={t("Type a thought")} onClick={() => setTyping(true)}>
          <Icon name="keyboard" />
        </button>
      </div>
    </div>
  );
}

/** Which captures just finished organizing in this session, so their thread draws once and is then still. */
function useJustOrganized(jobs: ReadonlyMap<string, OrganizeJob>, objectsOf: (captureId: string) => KnowledgeObject[]): ReadonlySet<string> {
  const [drawn, setDrawn] = useState<ReadonlySet<string>>(new Set());
  const previous = useRef<ReadonlyMap<string, OrganizeJob>>(new Map());
  useEffect(() => {
    const finished: string[] = [];
    for (const [id, job] of previous.current) {
      if (job.status === "organizing" && !jobs.has(id) && objectsOf(id).length > 0) finished.push(id);
    }
    previous.current = jobs;
    if (finished.length === 0) return;
    setDrawn((now) => new Set([...now, ...finished]));
    const timer = window.setTimeout(() => setDrawn((now) => new Set([...now].filter((id) => !finished.includes(id)))), 5000);
    return () => window.clearTimeout(timer);
  });
  return drawn;
}

function GhostKid({ width }: { width: number }) {
  return (
    <div className="m-kid ghost">
      <svg className="kind" viewBox="0 0 16 16" aria-hidden="true">
        <circle cx="8" cy="8" r="4.6" strokeDasharray="2 2.4" style={{ stroke: "var(--pencil)" }} />
      </svg>
      <span>
        <span className="skel m-skel-line" style={{ width: `${width}%` }} />
        <span className="skel m-skel-line short" style={{ width: `${width - 30}%` }} />
      </span>
    </div>
  );
}

function Outcome({ capture, objects, job, ready, onRetry, organized, organizedElsewhere, held, onReview }: { capture: Capture; objects: KnowledgeObject[]; job: OrganizeJob | undefined; ready: boolean; onRetry: () => void; organized: boolean; organizedElsewhere: boolean; held: number; onReview: () => void }) {
  const t = useT();
  const short = capture.id.slice(0, 8);
  if (job?.status === "queued" || job?.status === "organizing") {
    return (
      <>
        <p className="m-badge" role="status">
          {job.status === "queued" ? (
            <>
              <Icon name="check" small />
              {t("Capture saved · waiting to organize…")}
            </>
          ) : (
            <>
              <i className="m-dash" aria-hidden="true" />
              {t("Arthur is organizing…")}
            </>
          )}
        </p>
        <div className="m-kids pending">
          <GhostKid width={72} />
        </div>
      </>
    );
  }
  if (job?.status === "failed") {
    return (
      <div className="m-kids pending">
        <div className="m-kid ghost">
          <svg className="kind" viewBox="0 0 16 16" aria-hidden="true">
            <circle cx="8" cy="8" r="4.6" strokeDasharray="2 2.4" style={{ stroke: "var(--pencil)" }} />
          </svg>
          <span>
            <b className="m-fail-t" role="alert">
              {t("Your thought is saved.")}
            </b>
            <span className="m-fail-s">{t("Arthur couldn’t organize it just now. Nothing was lost.")}</span>
            {job.message && <span className="m-fail-why">{job.message}</span>}
            <button type="button" className="m-pbtn sm" onClick={onRetry} aria-label={translate("Retry organizing capture {short}", { short: short })}>
              <Icon name="retry" small />
              {t("Retry organizing")}
            </button>
          </span>
        </div>
      </div>
    );
  }
  if (held > 0 && objects.length === 0) {
    // Automatic Thought Evolution kept the note for the person instead of making an idea: it is saved, and it is waiting.
    return (
      <p className="m-empty-kid" role="status">
        {heldMessage(held)}{" "}
        <button type="button" className="m-tlink" onClick={onReview}>
          {t("Review")}
        </button>
      </p>
    );
  }
  if (job?.status === "empty") return <p className="m-empty-kid">{t("Nothing to organize in this one.")}</p>;
  // Organized, but every idea from it was moved to another project: that is not "not organized".
  if (objects.length === 0 && ready && organizedElsewhere) return <p className="m-empty-kid">{t("Its ideas are in other projects.")}</p>;
  if (objects.length === 0 && ready) {
    return (
      <div className="m-kids pending">
        <div className="m-kid ghost">
          <svg className="kind" viewBox="0 0 16 16" aria-hidden="true">
            <circle cx="8" cy="8" r="4.6" strokeDasharray="2 2.4" style={{ stroke: "var(--pencil)" }} />
          </svg>
          <span>
            <span className="m-fail-s">{t("Not organized yet.")}</span>
            <button type="button" className="m-pbtn sm" onClick={onRetry} aria-label={translate("Organize capture {short}", { short: short })}>
              {t("Organize now")}
            </button>
          </span>
        </div>
      </div>
    );
  }
  return organized ? (
    <p className="m-badge ok" role="status">
      <Icon name="check" small />
      {t("Organized")}
    </p>
  ) : null;
}

function Stream() {
  const t = useT();
  const captureOnly = useArthurClient().kind === "mobile";
  const { status, captures } = useCaptures();
  const { objects, jobs, distill, organizationLoaded, organized, status: knowledgeStatus, error: knowledgeError } = useKnowledge();
  const { active } = useProjects();
  const index = useRelationIndex();
  const { byObject } = useLineageSummaries();
  const { openIdea, openReview } = useMobileNav();
  const review = useReview();

  const [shownLimit, setShownLimit] = useState(RECENT);
  useEffect(() => setShownLimit(RECENT), [active?.id]);
  const shown = captures.slice(0, captureOnly ? shownLimit : RECENT);
  const objectsOf = (captureId: string) => objects.filter((object) => object.provenance.captureId === captureId);
  const justOrganized = useJustOrganized(jobs, objectsOf);

  const groups = useMemo(() => {
    const result: { label: string; captures: Capture[] }[] = [];
    for (const capture of shown) {
      const label = dayLabel(capture.createdAt);
      const last = result[result.length - 1];
      if (last && last.label === label) last.captures.push(capture);
      else result.push({ label, captures: [capture] });
    }
    return result;
  }, [shown]);

  return (
    <section className="m-stream" aria-label={t("Recent captures")}>
      {status === "loading" && <p role="status">{t("Loading captures…")}</p>}
      {knowledgeStatus === "error" && knowledgeError && <p role="alert">{knowledgeError}</p>}
      {status === "ready" && captures.length === 0 && (
        <div className="m-state">
          <h2>{t("Nothing captured yet")}</h2>
          <p>
            {t("Capture your first thought for")} {active?.isInbox ? translate("the Inbox") : (active?.name ?? translate("this project"))}{captureOnly ? t(". Sync with your computer to organize your captures.") : t(". Arthur turns it into ideas and keeps your original words next to them.")}
          </p>
        </div>
      )}
      {groups.map((group) => (
        <div key={group.label}>
          <div className="m-day">{group.label}</div>
          {group.captures.map((capture) => {
            const mine = objectsOf(capture.id);
            const drawn = justOrganized.has(capture.id);
            const job = captureOnly ? undefined : jobs.get(capture.id);
            return (
              <article key={capture.id} className={mine.length > 0 || job ? "m-group has-kids" : "m-group"} aria-label={translate("Capture {p0}", { p0: capture.id.slice(0, 8) })}>
                <div className="m-cap-row">
                  <span className="m-cap-dot">
                    <SourceIcon source={capture.source} />
                  </span>
                  <div>
                    <q className="m-cap-q">{excerpt(capture.content)}</q>
                    <div className="m-cap-meta">
                      <span>{SOURCE_LABELS[capture.source]}</span>
                      <span aria-hidden="true">·</span>
                      <time dateTime={capture.createdAt} title={formatMoment(capture.createdAt)}>
                        {relativeAge(capture.createdAt)}
                      </time>
                    </div>
                  </div>
                </div>
                {mine.length > 0 && (
                  <div className="m-kids">
                    {mine.map((object) => (
                      <button key={object.id} type="button" className={drawn ? "m-kid draw" : "m-kid"} onClick={() => openIdea(object.id)}>
                        <KindGlyph kind={object.kind} />
                        <span className="m-kid-text">
                          <span className="m-kid-top">
                            <span className="pill" style={{ ["--c" as string]: `var(--kind-${object.kind})` }}>
                              {KIND_LABELS[object.kind]}
                            </span>
                            <time dateTime={object.createdAt}>{relativeAge(object.createdAt)}</time>
                          </span>
                          <span className="m-kt">{object.title}</span>
                          <Margin source={capture.source} showSource={false} connections={index.countOf(object.id)} revisions={byObject.get(object.id)?.revisionCount} />
                        </span>
                      </button>
                    ))}
                  </div>
                )}
                {captureOnly ? (mine.length === 0 && !organized.has(capture.id) ? <p className="m-fine-left">{t("Saved on this device. Sync with your computer to organize it.")}</p> : null) : <Outcome capture={capture} objects={mine} job={job} ready={knowledgeStatus === "ready" && organizationLoaded} onRetry={() => void distill(capture.id)} organized={drawn} organizedElsewhere={organized.has(capture.id)} held={review.heldFor(capture.id)} onReview={openReview} />}
              </article>
            );
          })}
        </div>
      ))}
      {captureOnly && captures.length > shownLimit && <button type="button" className="m-pbtn" onClick={() => setShownLimit((limit) => limit + RECENT)}>{t("Show more captures")}</button>}
      {objects.length > 0 && <AllIdeas count={objects.length} />}
    </section>
  );
}

function AllIdeas({ count }: { count: number }) {
  const t = useT();
  const { go } = useNavigation();
  return (
    <div className="m-seeall">
      <button type="button" className="m-tlink" onClick={() => go("ideas")}>
        {t("All")} {count} {count === 1 ? translate("idea") : translate("ideas")}
        <Icon name="chev" small />
      </button>
    </div>
  );
}

export function MobileHome() {
  const t = useT();
  const captureOnly = useArthurClient().kind === "mobile";
  const { voiceFailure, dismissVoiceFailure, startVoice, micPermission, retryVoice, discardVoice, openAppSettings } = useCaptures();
  const { typing, setTyping, micHint, openSettings, openReview } = useMobileNav();
  const [hidRecovery, setHidRecovery] = useState(false);
  const voice = useVoiceAvailable();
  // Refused for good: the system will not ask again, so say so up front (not only after a failed attempt) and offer the way back.
  const settingsOnly = voice && micPermission === "denied_permanently";
  useEffect(() => {
    if (!settingsOnly) setHidRecovery(false);
  }, [settingsOnly]);
  const failure: VoiceFailure | null = voiceFailure ?? (settingsOnly && !hidRecovery ? { code: "microphone_permission_denied", message: translate("The microphone is turned off for Arthur, and the system won’t ask again. Allow it in the system settings, then come back.") } : null);

  return (
    <div className={typing ? "m-scroll m-home typing" : "m-scroll m-home"} data-screen="home">
      <header className="m-head m-head-home">
        <MobileBrand />
        <SettingsButton />
      </header>
      {!typing && (
        <>
          <h1 className="m-hero">
            {captureOnly ? t("Capture your thoughts.") : <>{t("Your thoughts,")} <em>{t("expanded.")}</em></>}
          </h1>
        </>
      )}
      <SpeakPage />
      {!typing && <AiOffNotice variant="mobile" onOpenSettings={openSettings} />}
      {!captureOnly && !typing && <ReviewNotice variant="mobile" onOpen={openReview} />}
      {!captureOnly && !typing && <AskEntry />}
      {micHint && !typing && voice && (
        <p className="m-hint" role="status">
          <Icon name="mic" small />
          {t("Tap Speak and the microphone will be requested. Nothing is recorded until then.")}
        </p>
      )}
      {failure && (
        <VoiceFailureCard
          failure={failure}
          voiceAvailable={voice}
          onRecord={() => void startVoice()}
          onType={() => {
            dismissVoiceFailure();
            setHidRecovery(true);
            setTyping(true);
          }}
          onDismiss={() => {
            dismissVoiceFailure();
            setHidRecovery(true);
          }}
          onRetry={() => void retryVoice()}
          onDiscard={() => void discardVoice()}
          onOpenSettings={failure.code === "microphone_permission_denied" && settingsOnly ? () => void openAppSettings() : undefined}
        />
      )}
      {!typing && <Stream />}
    </div>
  );
}
