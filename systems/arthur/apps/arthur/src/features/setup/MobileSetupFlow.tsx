import { useState } from "react";
import { Mark } from "../../components/icons";
import { useT } from "../../i18n";
import { useAiConfig } from "./ai-config-context";
import { KeyForm } from "./KeyForm";
import { VoiceRecognitionPanel } from "./VoiceRecognitionPanel";
import "./ai.css";

/** A capture device chooses speech recognition, without the desktop processing setup. */
export function MobileSetupFlow() {
  const t = useT();
  const ai = useAiConfig();
  const [savingMode, setSavingMode] = useState(false);
  const [finishing, setFinishing] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const recognition = ai.recognition;
  const cloud = recognition?.mode === "cloud";
  const stt = ai.config?.capabilities.find((row) => row.capability === "stt");
  const provider = ai.config?.providers.find((provider) => provider.id === stt?.provider);
  const voiceReady = recognition !== null && (cloud ? ai.isReady("stt") : recognition.mode !== "local" || recognition.modelState === "ready");

  async function finish() {
    if (finishing || savingMode) return;
    setFinishing(true);
    setError(null);
    try {
      await ai.completeSetup();
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : t("Setup could not be saved."));
    } finally {
      setFinishing(false);
    }
  }

  return (
    <main className="setup setup-mobile" aria-labelledby="mobile-setup-heading">
      <div className="setup-card">
        <div className="setup-brand"><Mark size={28} /><b>{t("Arthur Studio")}</b></div>
        <h1 id="mobile-setup-heading">{t("Choose speech recognition")}</h1>
        <p>{t("Choose Local, System or Cloud for voice capture. You can change this later in Settings.")}</p>
        <VoiceRecognitionPanel buttonClass="m-pbtn" onModeSavingChange={setSavingMode} />
        {cloud && provider && (
          ai.isReady("stt") ? <p role="status">{t("Cloud speech recognition is configured.")}</p> :
            <KeyForm provider={provider.id} providerName={provider.name} variant="mobile" />
        )}
        <div className="ai-actions">
          <button type="button" className="m-pbtn primary" disabled={!voiceReady || savingMode || finishing} onClick={() => void finish()}>{t("Continue")}</button>
          <button type="button" className="m-pbtn ghost" disabled={savingMode || finishing} onClick={() => void finish()}>{t("Use typing for now")}</button>
        </div>
        {error && <p role="alert" className="alert">{error}</p>}
      </div>
    </main>
  );
}
