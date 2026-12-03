import { DefaultGraphEmbedding } from "../projects/GraphEmbeddingSetup";
import { AutomaticConnectionsSetting } from "../graph/AutomaticConnectionsSetting";
import { useRef, useState } from "react";
import { AI_CAPABILITIES, type AiCapability, type AiCapabilityStatus, type AiProviderStatus, type LanguageProviderId, type ProviderTestResult } from "@arthur/contracts";
import { useArthurClient } from "../../hooks/use-arthur-client";
import { useSemanticRecall } from "../recall/use-semantic-recall";
import { useSpeechSource } from "../speech/speech-context";
import { useAiConfig } from "./ai-config-context";
import { CAPABILITY_FALLBACK, CAPABILITY_LABEL, OUTCOME_DETAIL, OUTCOME_LABEL } from "./ai-copy";
import { KeyForm } from "./KeyForm";
import { VoiceRecognitionPanel } from "./VoiceRecognitionPanel";
import "./ai.css";
import { useT, translate } from "../../i18n";
import { graphAnalysisDisclosureNote } from "../../i18n/graph-analysis-text";
import { PROVIDER_SETTINGS_COPY } from "../../i18n/provider-settings-text";

type Variant = "desktop" | "mobile";

/**
 * Desktop groups providers by role. Capture devices show only the speech provider key in Cloud mode.
 * Credential controls act on the provider account and show only whether its key is saved.
 */
export function AiVoiceSettings({ variant }: { variant: Variant }) {
  const t = useT();
  const client = useArthurClient();
  const ai = useAiConfig();
  const [editing, setEditing] = useState<string | null>(null);
  const [confirmRemove, setConfirmRemove] = useState<string | null>(null);
  const [removeError, setRemoveError] = useState<string | null>(null);
  const [confirmContributor, setConfirmContributor] = useState(false);
  const [switchError, setSwitchError] = useState<string | null>(null);
  const [switching, setSwitching] = useState(false);
  const [languageChanged, setLanguageChanged] = useState(false);
  const testGeneration = useRef(0);
  const [tests, setTests] = useState<Partial<Record<AiCapability, ProviderTestResult | "running" | "failed">>>({});
  const mobile = variant === "mobile";
  const captureOnly = client.kind === "mobile";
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
  const rows = config.capabilities.filter((row) => {
    if (row.capability === "stt") return client.capabilities.voiceCapture && ai.recognition?.mode === "cloud";
    return !captureOnly && !mobile && (row.capability !== "tts" || client.capabilities.speechOutput);
  });
    const language = rows.find((row) => row.capability === "llm");
  const providerOf = (row: AiCapabilityStatus): AiProviderStatus | undefined => config.providers.find((p) => p.id === row.provider);

  const resetTests = () => {
    testGeneration.current += 1;
    setTests({});
  };

  const chooseLanguage = async (provider: LanguageProviderId) => {
    setSwitchError(null);
    setSwitching(true);
    try {
      await ai.selectLanguageProvider(provider, provider === "opencode" ? true : undefined);
      setConfirmContributor(false);
      setLanguageChanged(true);
      resetTests();
    } catch (failure) {
      setSwitchError(failure instanceof Error ? failure.message : translate("Could not save the text provider."));
    } finally {
      setSwitching(false);
    }
  };

  const runTest = async (capability: AiCapability) => {
    const generation = testGeneration.current;
    setTests((current) => ({ ...current, [capability]: "running" }));
    try {
      const result = await ai.testProvider(capability);
      if (generation === testGeneration.current) setTests((current) => ({ ...current, [capability]: result }));
    } catch {
      if (generation === testGeneration.current) setTests((current) => ({ ...current, [capability]: "failed" }));
    }
  };

  const remove = async (providerId: AiProviderStatus["id"]) => {
    setRemoveError(null);
    try {
      await ai.deleteCredential(providerId);
      resetTests();
      setConfirmRemove(null);
    } catch (failure) {
      setRemoveError(failure instanceof Error ? failure.message : translate("The key could not be removed."));
    }
  };

  const renderProvider = (provider: AiProviderStatus, textOption = false) => {
    const sharing = (mobile && !captureOnly ? config.capabilities : rows).filter((row) => row.provider === provider.id);
    const open = editing === provider.id;
    const active = textOption && language?.provider === provider.id;
    const showLanguageTest = active && provider.hasCredential;
    const alternative = textOption && !active && provider.hasCredential && provider.id !== "drex" ? provider.id : null;
    const contributorConfirmation = confirmContributor && alternative === "opencode";
    return (
      <div className="ai-provider" key={provider.id} role="group" aria-label={provider.name}>
        <div className="ai-provider-h">
          <b>{provider.name}</b>
          {active && provider.hasCredential && <span className="ai-active-provider">{t("Active for text")}</span>}
          <span className="ai-key-state" data-configured={provider.hasCredential}>
            {textOption
              ? provider.hasCredential ? t("Key saved") : t("No key saved")
              : provider.hasCredential ? translate("{name} key •••••••• configured", { name: provider.name }) : translate("No {name} key", { name: provider.name })}
          </span>
        </div>
        {provider.id === "drex" && (
          <p className="ai-fine">{graphAnalysisDisclosureNote()} {t("Thought Evolution also uses this key with its own permission.")}</p>
        )}
        {showLanguageTest && <p className="ai-fine">{language.models.join(", ")}</p>}
        {open ? (
          <KeyForm provider={provider.id} providerName={provider.name} variant={variant} submitLabel={provider.hasCredential ? translate("Replace key") : translate("Save key")} onSaved={() => {
            setEditing(null);
            if (textOption && provider.id === "opencode" && !active) setLanguageChanged(true);
            resetTests();
          }} onCancel={() => setEditing(null)} />
        ) : (
          <div className="ai-actions">
            <button type="button" className={btn} disabled={switching} onClick={() => {
              setConfirmContributor(false);
              setEditing(provider.id);
            }}>
              {provider.hasCredential ? translate("Change key") : translate("Add key")}
            </button>
            {alternative && !contributorConfirmation && (
              <button type="button" className="btn primary" disabled={switching} onClick={() => {
                setSwitchError(null);
                if (alternative === "opencode") setConfirmContributor(true);
                else void chooseLanguage(alternative);
              }}>
                {translate("Use {name}", { name: provider.name })}
              </button>
            )}
            {showLanguageTest && (
              <button type="button" className={btn} disabled={tests.llm === "running"} onClick={() => void runTest("llm")} aria-label={translate("Test {label}", { label: CAPABILITY_LABEL.llm })}>
                {tests.llm === "running" ? t("Testing…") : t("Test")}
              </button>
            )}
            {provider.hasCredential && confirmRemove !== provider.id && (
              <button type="button" className={`${btn} ghost`} disabled={switching} onClick={() => {
                setConfirmContributor(false);
                setConfirmRemove(provider.id);
              }}>
                {t("Remove key")}
              </button>
            )}
          </div>
        )}
        {showLanguageTest && (
          <TestResult result={tests.llm} variant={variant} openCode={provider.id === "opencode"} />
        )}
        {contributorConfirmation && (
          <div className="ai-confirm" role="group" aria-label={t("OpenCode Go data use")}>
            <p>{t("Meta may use submitted text and generated outputs to train its models.")}</p>
            <div className="ai-actions">
              <button type="button" className="btn primary" disabled={switching} onClick={() => void chooseLanguage("opencode")}>{t("Use OpenCode Go")}</button>
              <button type="button" className="btn ghost" disabled={switching} onClick={() => setConfirmContributor(false)}>{t("Cancel")}</button>
            </div>
          </div>
        )}
        {confirmRemove === provider.id && (
          <div className="ai-confirm" role="group" aria-label={translate("Remove the {name} key", { name: provider.name })}>
            <p>
              {t("Remove the")} {provider.name} {t("key?")}{" "}
              {provider.id === "drex"
                ? t("Cognitive Graph analysis and Thought Evolution will pause until a Drex key is saved.")
                : provider.id !== "opencode" && !mobile
                  ? PROVIDER_SETTINGS_COPY.removeVoiceAndEmbeddings
                  : null}
              {active && <> {t("Text generation will pause until you add a key or choose the other provider.")}</>}
              {mobile && sharing.length > 0
                ? <> {sharing.map((row) => CAPABILITY_LABEL[row.capability]).join(", ")} {t("will stop working until you add a key. Your captures and ideas stay exactly as they are.")}</>
                : <> {t("Your captures and ideas stay exactly as they are.")}</>}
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
  };

  return (
    <div className="ai" data-variant={variant}>
      {client.capabilities.voiceCapture && <VoiceRecognitionPanel buttonClass={btn} />}
      {mobile ? config.providers.filter((provider) => !captureOnly || rows.some((row) => row.provider === provider.id)).map((provider) => renderProvider(provider)) : (
        <>
          <section className="ai-provider-group" aria-labelledby="ai-system-two">
            <h4 id="ai-system-two">{t("System Two")} <span>{t("Text generation")}</span></h4>
            <p>{PROVIDER_SETTINGS_COPY.textChoice}</p>
            <p className="ai-fine">{t("These features send relevant text to the selected cloud provider.")}</p>
            {config.providers.filter((provider) => provider.id !== "drex").map((provider) => renderProvider(provider, true))}
            {switchError && <p role="alert" className="alert">{switchError}</p>}
            {languageChanged && <p role="status">{t("Restart Arthur to use the selected provider in Thought Evolution.")}</p>}
          </section>
          <section className="ai-provider-group" aria-labelledby="ai-system-one">
            <h4 id="ai-system-one">{t("System One")} <span>{t("Classification")}</span></h4>
            {config.providers.filter((provider) => provider.id === "drex").map((provider) => renderProvider(provider))}
          </section>
          <p className="ai-fine">{PROVIDER_SETTINGS_COPY.voiceAndEmbeddings}</p>
        </>
      )}

      {!mobile && <ul className="ai-rows">
        {AI_CAPABILITIES.filter((capability) => capability !== "llm").map((capability) => rows.find((row) => row.capability === capability)).filter((row): row is AiCapabilityStatus => row !== undefined).map((row) => (
          <CapabilityRow key={row.capability} row={row} provider={providerOf(row)} variant={variant} test={tests[row.capability]} onChange={() => setEditing(row.provider)} onTest={() => void runTest(row.capability)} />
        ))}
      </ul>}

      {!captureOnly && <DefaultGraphEmbedding />}
      {!mobile && <AutomaticConnectionsSetting variant={variant} />}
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
