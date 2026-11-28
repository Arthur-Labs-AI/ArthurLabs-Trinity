import { useEffect, useRef, useState, type FormEvent, type KeyboardEvent } from "react";
import { isMod, modLabel } from "../../app/shortcuts";
import { useVoiceAvailable } from "../setup/ai-config-context";
import { Icon } from "../../components/icons";
import { useProjects } from "../projects/projects-context";
import { useCaptures } from "./captures-context";
import { isVoiceBusy, type VoiceState } from "./use-captures";
import "./capture.css";
import { useT, msg, lazyMessages, translate } from "../../i18n";

const VOICE_STATUS: Partial<Record<VoiceState, string>> = lazyMessages({
  requesting_permission: msg("Requesting microphone permission…"),
  ready: msg("Recording limit reached"),
  finalizing: msg("Finalizing recording…"),
  starting: msg("Starting the microphone…"),
  recording: msg("Recording…"),
  transcribing: msg("Transcribing…"),
});

function RecTimer({ elapsedMs }: { elapsedMs: number }) {
  const seconds = Math.floor(elapsedMs / 1000);
  const mm = String(Math.floor(seconds / 60)).padStart(2, "0");
  const ss = String(seconds % 60).padStart(2, "0");
  return (
    <span className="rec-time" aria-hidden="true">
      <i />
      {mm}:{ss}
    </span>
  );
}

/**
 * The one place a thought is captured: typed or spoken. Saving only persists the Capture; organizing it into ideas
 * starts afterwards (see AutoOrganize) and can never fail or undo the capture.
 */
export function CaptureComposer({ compact = false, autoFocus = false, onSaved }: { compact?: boolean; autoFocus?: boolean; onSaved?: () => void }) {
  const t = useT();
  const voiceAvailable = useVoiceAvailable();
  const {
    saving, error, save, voiceState, voiceSample, voiceFailure,
    startVoice, stopVoice, cancelVoice, retryVoice, discardVoice, openAppSettings,
  } = useCaptures();
  const { active } = useProjects();
  const [draft, setDraft] = useState("");
  const input = useRef<HTMLTextAreaElement>(null);

  useEffect(() => {
    if (autoFocus) input.current?.focus();
  }, [autoFocus]);

  async function submit() {
    if (draft.trim().length === 0 || saving) return;
    if (await save(draft)) {
      setDraft("");
      onSaved?.();
    }
  }

  function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    void submit();
  }

  function handleKeyDown(event: KeyboardEvent<HTMLTextAreaElement>) {
    if (event.key === "Enter" && isMod(event)) {
      event.preventDefault();
      void submit();
    }
  }

  const status = VOICE_STATUS[voiceState];
  const hasRecording = voiceState === "recording" || voiceState === "ready";

  async function saveRecording(action: () => Promise<boolean>) {
    if (await action() && !input.current?.value.trim()) onSaved?.();
  }

  return (
    <form className={compact ? "composer compact" : "composer"} onSubmit={handleSubmit} aria-label={t("Capture a thought")}>
      <label htmlFor={compact ? "capture-input-dialog" : "capture-input"} className="visually-hidden">
        {t("Thought")}
      </label>
      <textarea
        ref={input}
        id={compact ? "capture-input-dialog" : "capture-input"}
        rows={2}
        placeholder={t("Capture a thought…")}
        value={draft}
        onChange={(event) => setDraft(event.target.value)}
        onKeyDown={handleKeyDown}
      />
      {status && (
        <p role="status" className="composer-status">
          <span>{status}</span>
          {voiceState === "recording" && <>
            <RecTimer elapsedMs={voiceSample.elapsedMs} />
            <meter aria-hidden="true" className="composer-level" min={0} max={1} value={voiceSample.level} />
          </>}
        </p>
      )}
      <div className="composer-bar">
        <span className="spacer" />
        {active && !active.isInbox && <span className="hint into">{t("Into")} {active.name}</span>}
        <span className="hint">{t("Arthur organizes it after you capture")}</span>
        {hasRecording ? (
          <>
            <button type="button" className="btn ghost" onClick={() => void cancelVoice()}>{t("Discard recording")}</button>
            <button type="button" className="speak recording" onClick={() => void saveRecording(stopVoice)} aria-label={t("Stop recording")}>
              <Icon name="stop" />
              {t("Stop")}
            </button>
          </>
        ) : voiceAvailable && (
          <button type="button" className="speak speak-icon" onClick={() => void startVoice()} disabled={isVoiceBusy(voiceState)} aria-label={t("Start recording")} title={t("Speak")}>
            <Icon name="mic" />
          </button>
        )}
        <button type="submit" className="btn primary" disabled={saving || draft.trim().length === 0}>
          {saving ? translate("Saving…") : translate("Capture")} <kbd style={{ borderColor: "currentColor", color: "inherit", opacity: 0.6 }}>{modLabel()}↵</kbd>
        </button>
      </div>
      {error && (
        <p role="alert" className="alert composer-alert">
          {error}
        </p>
      )}
      {voiceState === "retryable" && (
        <div className="composer-bar">
          <button type="button" className="btn" onClick={() => void saveRecording(retryVoice)}>{t("Retry transcription")}</button>
          <button type="button" className="btn ghost" onClick={() => void discardVoice()}>{t("Discard recording")}</button>
        </div>
      )}
      {voiceFailure?.code === "microphone_permission_denied" && (
        <button type="button" className="btn" onClick={() => void openAppSettings()}>{t("Open system settings")}</button>
      )}
    </form>
  );
}
