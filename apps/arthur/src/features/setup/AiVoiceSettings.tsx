import { AutomaticConnectionsSetting } from "../graph/AutomaticConnectionsSetting";
import { useState } from "react";
import { AI_CAPABILITIES, type AiCapability, type AiCapabilityStatus, type AiProviderStatus, type ProviderTestResult } from "@arthur/contracts";
import { useArthurClient } from "../../hooks/use-arthur-client";
import { useSemanticRecall } from "../recall/use-semantic-recall";
import { useSpeechSource } from "../speech/speech-context";
import { useAiConfig } from "./ai-config-context";
import { CAPABILITY_FALLBACK, CAPABILITY_LABEL, OUTCOME_DETAIL, OUTCOME_LABEL } from "./ai-copy";
import { KeyForm } from "./KeyForm";
import "./ai.css";
import { useT, translate } from "../../i18n";

type Variant = "desktop" | "mobile";

/**
 * Settings → AI & Voice. One row per capability: provider, model, status, Change, Test. The credential belongs to the provider
 * account, so Change and Remove act on that account and say which capabilities share it. A saved key is never displayed or
 * reconstructed: only "configured" is shown.
 */
export function AiVoiceSettings({ variant }: { variant: Variant }) {
  const t = useT();
  const client = useArthurClient();
  const ai = useAiConfig();
  const [editing, setEditing] = useState<string | null>(null);
  const [confirmRemove, setConfirmRemove] = useState<string | null>(null);
  const [removeError, setRemoveError] = useState<string | null>(null);
  const [tests, setTests] = useState<Partial<Record<AiCapability, ProviderTestResult | "running" | "failed">>>({});
  const mobile = variant === "mobile";
  const btn = mobile ? "m-pbtn" : "btn";

  if (ai.status === "loading") return <p role="status">{t("Reading the AI settings…")}</p>;
  if (ai.status === "error" || !ai.config) {
    return (
      <p role="alert" className={mobile ? "m-note-block err" : "alert"}>
        {t("Could not read the AI settings.")}
      </p>
    );
  }

  const config = ai.config;
  // Voice Capture only exists where the device can record; do not show a row that can never work here.
  const rows = config.capabilities.filter((row) => (row.capability !== "stt" || client.capabilities.voiceCapture) && (row.capability !== "tts" || client.capabilities.speechOutput));
  const providerOf = (row: AiCapabilityStatus): AiProviderStatus | undefined => config.providers.find((p) => p.id === row.provider);

  const runTest = async (capability: AiCapability) => {
    setTests((current) => ({ ...current, [capability]: "running" }));
    try {
      const result = await ai.testProvider(capability);
      setTests((current) => ({ ...current, [capability]: result }));
    } catch {
      setTests((current) => ({ ...current, [capability]: "failed" }));
    }
  };

  const remove = async (providerId: AiProviderStatus["id"]) => {
    setRemoveError(null);
    try {
      await ai.deleteCredential(providerId);
      setTests({});
      setConfirmRemove(null);
    } catch (failure) {
      setRemoveError(failure instanceof Error ? failure.message : translate("The key could not be removed."));
    }
  };

  return (
    <div className="ai" data-variant={variant}>
      <p className="ai-lead">{t("Your knowledge stays on this device. Arthur uses an AI provider only for the requests below.")}</p>
      {client.capabilities.voiceCapture && <p>{t("Speech is transcribed by a cloud speech service. The recording is deleted once it has been transcribed; only the text is kept.")}</p>}
      <p>{t("Organizing a capture, and finding connections, send the text of your captures and ideas to a cloud model.")}</p>

      {config.providers.map((provider) => {
        const sharing = rows.filter((row) => row.provider === provider.id);
        const open = editing === provider.id;
        return (
          <div className="ai-provider" key={provider.id} role="group" aria-label={provider.name}>
            <div className="ai-provider-h">
              <b>{provider.name}</b>
              <span className="ai-key-state" data-configured={provider.hasCredential}>
                {provider.hasCredential ? translate("{name} key •••••••• configured", { name: provider.name }) : translate("No {name} key", { name: provider.name })}
              </span>
            </div>
            {provider.id === "drex" && (
              <p className="ai-fine">{t("Drex Max v1.1 classifies relationships when you run Find connections in a project with Cognitive Graph enabled. Graph analysis also needs OpenAI and your consent before any source data is sent.")}</p>
            )}
            {provider.id === "opencode" && (
              <p className="ai-fine">{t("Use your OpenCode Go key for Muse Spark 1.3 Contributor text generation.")}</p>
            )}
            {open ? (
              <KeyForm provider={provider.id} providerName={provider.name} variant={variant} submitLabel={provider.hasCredential ? translate("Replace key") : translate("Save key")} onSaved={() => { setEditing(null); setTests({}); }} onCancel={() => setEditing(null)} />
            ) : (
              <div className="ai-actions">
                <button type="button" className={btn} onClick={() => setEditing(provider.id)}>
                  {provider.hasCredential ? translate("Change key") : translate("Add key")}
                </button>
                {provider.hasCredential && confirmRemove !== provider.id && (
                  <button type="button" className={`${btn} ghost`} onClick={() => setConfirmRemove(provider.id)}>
                    {t("Remove key")}
                  </button>
                )}
              </div>
            )}
            {confirmRemove === provider.id && (
              <div className="ai-confirm" role="group" aria-label={translate("Remove the {name} key", { name: provider.name })}>
                <p>
                  {t("Remove the")} {provider.name} {t("key?")}{provider.id !== "opencode" && <> {provider.id === "drex" ? t("Cognitive Graph analysis") : sharing.map((row) => CAPABILITY_LABEL[row.capability]).join(", ")} {t("will stop working until you add a key. Your captures and ideas stay exactly as they are.")}</>}
                </p>
                {removeError && (
                  <p role="alert" className={mobile ? "m-note-block err" : "alert"}>
                    {removeError}
                  </p>
                )}
                <div className="ai-actions">
                  <button type="button" className={`${btn} primary`} onClick={() => void remove(provider.id)}>
                    {t("Remove key")}
                  </button>
                  <button type="button" className={`${btn} ghost`} onClick={() => setConfirmRemove(null)}>
                    {t("Keep")}
                  </button>
                </div>
              </div>
            )}
          </div>
        );
      })}

      <ul className="ai-rows">
        {AI_CAPABILITIES.map((capability) => rows.find((row) => row.capability === capability)).filter((row): row is AiCapabilityStatus => row !== undefined).map((row) => (
          <CapabilityRow key={row.capability} row={row} provider={providerOf(row)} variant={variant} test={tests[row.capability]} onChange={() => setEditing(row.provider)} onTest={() => void runTest(row.capability)} />
        ))}
      </ul>

      <AutomaticConnectionsSetting variant={variant} />
    </div>
  );
}

function CapabilityRow({ row, provider, variant, test, onChange, onTest }: { row: AiCapabilityStatus; provider: AiProviderStatus | undefined; variant: Variant; test: ProviderTestResult | "running" | "failed" | undefined; onChange: () => void; onTest: () => void }) {
  const t = useT();
  const mobile = variant === "mobile";
  const btn = mobile ? "m-pbtn" : "btn";
  const ready = row.status === "ready";
  const label = CAPABILITY_LABEL[row.capability];

  return (
    <li className="ai-row" data-capability={row.capability} data-status={row.status}>
      <div className="ai-row-h">
        <h3>{label}</h3>
        <span className="ai-status" data-ready={ready}>
          {ready ? (row.provider === "opencode" ? t("Key saved") : t("Ready")) : t("Needs a key")}
        </span>
      </div>
      <dl className="ai-kv">
        <dt>{t("Provider")}</dt>
        <dd>{row.providerName}</dd>
        <dt>{t("Model")}</dt>
        <dd>{row.models.join(", ")}</dd>
        {row.voice && (
          <>
            <dt>{t("Voice")}</dt>
            <dd>{row.voice}</dd>
          </>
        )}
      </dl>
      {row.capability === "tts" && <p className="ai-fine">{t("Listening sends the text of the answer you choose to")} {row.providerName} {t("to be spoken. Nothing is sent until you tap Listen or Test voice, and the audio is deleted as it plays.")}</p>}
      {row.capability === "embeddings" && <ConsentLine ready={ready} providerName={row.providerName} />}
      {!ready && <p className="ai-fallback">{CAPABILITY_FALLBACK[row.capability]}</p>}
      <div className="ai-actions">
        <button type="button" className={btn} onClick={onChange} aria-label={translate("Change the {providerName} key used for {label}", { providerName: row.providerName, label: label })}>
          {provider?.hasCredential ? translate("Change") : translate("Add key")}
        </button>
        <button type="button" className={btn} onClick={onTest} disabled={test === "running" || !ready} aria-label={translate("Test {label}", { label: label })}>
          {test === "running" ? translate("Testing…") : translate("Test")}
        </button>
      </div>
      <TestResult result={test} variant={variant} openCode={row.provider === "opencode"} />
      {row.capability === "tts" && <TestVoice ready={ready} variant={variant} />}
    </li>
  );
}

/** "Test voice": speaks one short fixed Arthur sentence. It is its own source, so it never shows an answer's Listen state. */
function TestVoice({ ready, variant }: { ready: boolean; variant: Variant }) {
  const speech = useSpeechSource("settings-test");
  const btn = variant === "mobile" ? "m-pbtn" : "btn";
  return (
    <>
      <div className="ai-actions">
        <button type="button" className={btn} disabled={!ready} onClick={() => void (speech.active ? speech.stop() : speech.test())}>
          {speech.active ? translate("Stop") : translate("Test voice")}
        </button>
      </div>
      {speech.error && (
        <p role="status" className="ai-result" data-good="false">
          {speech.error}
        </p>
      )}
    </>
  );
}

/** Semantic Recall is the user's own choice and is never implied by a connection, so the two facts are shown separately. */
function ConsentLine({ ready, providerName }: { ready: boolean; providerName: string }) {
  const t = useT();
  const { value } = useSemanticRecall();
  const on = value?.enabled ?? false;
  return (
    <p className="ai-consent" role="status">
      {ready ? translate("{providerName} connected", { providerName: providerName }) : translate("No {providerName} key", { providerName: providerName })} {t("· Semantic Recall")} {on ? "On" : translate("Off")}
      {ready && !on ? translate(". Connecting doesn’t turn it on; that is its own setting below.") : ""}
    </p>
  );
}

export function TestResult({ result, variant, openCode = false }: { result: ProviderTestResult | "running" | "failed" | undefined; variant: Variant; openCode?: boolean }) {
  const t = useT();
  if (!result || result === "running") return null;
  if (result === "failed") {
    return (
      <p role="alert" className={variant === "mobile" ? "m-note-block err" : "alert"}>
        {t("The test couldn’t run.")}
      </p>
    );
  }
  const good = result.outcome === "connected";
  const detail = openCode && good ? t("OpenCode Go accepted the key and listed the model. This test used no inference.")
    : openCode && result.outcome === "unavailable" ? t("Check the OpenCode Go subscription, usage limits, and Contributor model access.")
    : OUTCOME_DETAIL[result.outcome];
  return (
    <p role="status" className="ai-result" data-outcome={result.outcome} data-good={good}>
      <b>{OUTCOME_LABEL[result.outcome]}.</b> {detail}
    </p>
  );
}
