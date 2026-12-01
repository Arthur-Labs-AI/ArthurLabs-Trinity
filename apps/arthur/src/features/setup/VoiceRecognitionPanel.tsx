import { useEffect, useState } from "react";
import type { SpeechRecognitionMode, SystemSpeechStatus } from "@arthur/contracts";
import { useArthurClient } from "../../hooks/use-arthur-client";
import { getLanguage, useT } from "../../i18n";
import { voiceRecognitionText } from "../../i18n/voice-recognition-text";
import { useAiConfig } from "./ai-config-context";

export function VoiceRecognitionPanel({ buttonClass, onContinue, onModeSavingChange }: { buttonClass: string; onContinue?: () => void; onModeSavingChange?: (saving: boolean) => void }) {
  const t = useT();
  const client = useArthurClient();
  const { recognition, setRecognition, isUnavailable } = useAiConfig();
  const language = getLanguage();
  const [system, setSystem] = useState<SystemSpeechStatus | null>(null);
  const [busy, setBusy] = useState<"selection" | "download" | "delete" | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [confirmCloud, setConfirmCloud] = useState(false);
  const mode = recognition?.mode;
  const downloading = busy === "download" || recognition?.modelState === "downloading";

  useEffect(() => { onModeSavingChange?.(busy === "selection"); }, [busy, onModeSavingChange]);

  useEffect(() => {
    if (mode !== "system") return;
    let active = true;
    const check = () => {
      setSystem(null);
      void client.checkSystemRecognition(language).then(
        (status) => { if (active) setSystem(status); },
        () => { if (active) setSystem("unavailable"); },
      );
    };
    const onVisible = () => { if (document.visibilityState === "visible") check(); };
    check();
    document.addEventListener("visibilitychange", onVisible);
    return () => {
      active = false;
      document.removeEventListener("visibilitychange", onVisible);
    };
  }, [client, language, mode]);

  useEffect(() => {
    if (!downloading) return;
    let active = true;
    let timer: ReturnType<typeof setTimeout>;
    const poll = async () => {
      try {
        const status = await client.getVoiceRecognition();
        if (active) setRecognition(status);
      } finally {
        if (active) timer = setTimeout(() => void poll().catch(() => undefined), 300);
      }
    };
    timer = setTimeout(() => void poll().catch(() => undefined), 300);
    return () => { active = false; clearTimeout(timer); };
  }, [client, downloading, setRecognition]);

  async function apply(action: NonNullable<typeof busy>, next?: SpeechRecognitionMode) {
    setBusy(action);
    setError(null);
    try {
      if (action === "download") {
        setRecognition(await client.downloadWhisperModel());
      } else if (action === "delete") {
        setRecognition(await client.deleteWhisperModel());
      } else if (next) {
        setRecognition(await client.setVoiceRecognitionMode(next));
        setConfirmCloud(false);
      }
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : String(failure));
      if (action === "download") {
        await client.getVoiceRecognition().then(setRecognition, () => undefined);
      }
    } finally {
      setBusy(null);
    }
  }

  const continueAction = onContinue && (
    <div className="ai-actions">
      <button type="button" className={`${buttonClass} primary`} onClick={onContinue} disabled={busy === "selection" || downloading}>
        {t("Continue")}
      </button>
    </div>
  );
  if (!recognition) return <><p role="status">{t("Reading speech recognition settings…")}</p>{continueAction}</>;

  const systemMessage = system === "ready" ? t("On-device recognition is ready.") :
    system === "unsupported_language" ? t("System recognition does not support the app language on this device.") :
    system === "language_not_installed" ? t("Install offline recognition for the app language in your device settings.") :
    system === "permission_denied" ? t("Allow speech recognition for Arthur in your device settings.") :
    system === "unavailable" ? t("On-device system recognition is unavailable.") :
    t("Checking system recognition…");

  return (
    <>
      <section className="ai-provider" aria-label={t("Speech recognition")}>
        <div className="ai-key">
          <label htmlFor="voice-recognition-mode"><b>{t("Speech recognition")}</b></label>
          <select
            id="voice-recognition-mode"
            value={confirmCloud ? "cloud" : mode}
            disabled={busy !== null || downloading}
            onChange={(event) => {
              const selected = event.target.value as SpeechRecognitionMode;
              if (client.kind === "desktop" && selected === "cloud" && mode !== "cloud") {
                setError(null);
                setConfirmCloud(true);
              } else {
                setConfirmCloud(false);
                if (selected !== mode) void apply("selection", selected);
              }
            }}
          >
            <option value="system">{t("System")}</option>
            <option value="local">{client.kind === "desktop" ? voiceRecognitionText.offlineLabel : t("Local")}</option>
            <option value="cloud">{t("Cloud")}</option>
          </select>
        </div>
        {mode === "system" && !confirmCloud && (
          <>
            <p>{t("Uses your device’s offline speech recognition and the app language.")}</p>
            <p role="status">{systemMessage}</p>
          </>
        )}
        {(mode === "cloud" || confirmCloud) && (
          <>
            <p>{voiceRecognitionText.cloudDisclosure}</p>
            {confirmCloud && (
              <div className="ai-actions">
                <button type="button" className={buttonClass} disabled={busy !== null} onClick={() => void apply("selection", "cloud")}>{voiceRecognitionText.authorizeCloud}</button>
                <button type="button" className={buttonClass} disabled={busy !== null} onClick={() => setConfirmCloud(false)}>{t("Cancel")}</button>
              </div>
            )}
            {onContinue && isUnavailable("stt") && <p>{t("Cloud speech recognition requires an API key. You can add it in the next step.")}</p>}
          </>
        )}
        {mode === "local" && !confirmCloud && (
          <>
            <p>{recognition.modelBundled ? voiceRecognitionText.bundledDisclosure : voiceRecognitionText.localDisclosure}</p>
            {recognition.modelState === "unavailable" ? <p role="status">{recognition.modelBundled ? voiceRecognitionText.bundledUnavailable : voiceRecognitionText.localUnavailable}</p> :
              downloading ? (
                <progress aria-label={voiceRecognitionText.modelProgress} max={recognition.totalBytes || 1} value={recognition.receivedBytes} />
              ) : recognition.modelState === "ready" ? (
                recognition.modelBundled ? <p role="status">{voiceRecognitionText.bundledReady}</p> :
                  onContinue ? <p role="status">{t("The model is downloaded.")}</p> :
                  <button type="button" className={buttonClass} disabled={busy !== null} onClick={() => void apply("delete")}>{t("Delete model")}</button>
              ) : (
                <button type="button" className={buttonClass} disabled={busy !== null} onClick={() => void apply("download")}>{t("Download model")}</button>
              )}
          </>
        )}
        {error && <p role="alert">{error}</p>}
      </section>
      {continueAction}
    </>
  );
}
