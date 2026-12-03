import { useState, type FormEvent } from "react";
import { SETUP_PROVIDER, type GraphEmbeddingSelection, type LanguageProviderId } from "@arthur/contracts";
import { Mark } from "../../components/icons";
import { useArthurClient } from "../../hooks/use-arthur-client";
import { useT } from "../../i18n";
import { GraphEmbeddingFields } from "../projects/GraphEmbeddingSetup";
import { useProjects } from "../projects/projects-context";
import { useAiConfig } from "./ai-config-context";
import { KeyForm } from "./KeyForm";
import "./ai.css";

const STEPS = ["System One", "System Two", "Embeddings", "First project"] as const;

export function SetupFlow() {
  const t = useT();
  const client = useArthurClient();
  const ai = useAiConfig();
  const projects = useProjects();
  const currentLanguage = ai.config?.capabilities.find((item) => item.capability === "llm")?.provider;
  const [language, setLanguage] = useState<LanguageProviderId>(currentLanguage === "opencode" ? "opencode" : SETUP_PROVIDER);
  const [contributorConsent, setContributorConsent] = useState(false);
  const [step, setStep] = useState(ai.config?.setupCompleted && ai.config.defaultGraphEmbedding ? 3 : 0);
  const [embedding, setEmbedding] = useState<GraphEmbeddingSelection | null>(ai.config?.defaultGraphEmbedding ?? null);
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [createdId, setCreatedId] = useState<string | null>(null);
  const mobile = client.kind === "mobile";
  const variant = mobile ? "mobile" : "desktop";
  const btn = mobile ? "m-pbtn" : "btn";
  const provider = (id: string) => ai.config?.providers.find((item) => item.id === id);
  const configured = (id: string) => provider(id)?.hasCredential;
  const next = () => setStep((value) => value + 1);
  const restorable = projects.archived.filter((project) => !project.isInbox);

  async function perform(action: () => Promise<void>) {
    if (busy) return;
    setBusy(true);
    setError(null);
    try {
      await action();
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : t("Setup could not be saved."));
    } finally {
      setBusy(false);
    }
  }

  async function openProject(id: string) {
    await client.setActiveProject(id);
    await projects.reloadAll();
    await ai.completeSetup();
  }

  function finish(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!name.trim()) return;
    void perform(async () => {
      const id = createdId ?? (await client.createProject(name)).id;
      setCreatedId(id);
      await openProject(id);
    });
  }

  return (
    <main className={`setup${mobile ? " setup-mobile" : ""}`} aria-labelledby="setup-h" data-step={step}>
      <div className="setup-card">
        <div className="setup-brand"><Mark size={28} /><b>{t("Arthur Studio")}</b></div>
        <ol className="setup-progress" aria-label={t("Setup progress")}>
          {STEPS.map((label, index) => <li key={label} aria-current={step === index ? "step" : undefined}>{t(label)}</li>)}
        </ol>
        <h1 id="setup-h">{t(STEPS[step]!)}</h1>

        {step === 0 && (
          <>
            <p>{t("Connect Drex to classify possible connections between ideas.")}</p>
            {configured("drex")
              ? <button type="button" className={`${btn} primary`} onClick={next}>{t("Continue")}</button>
              : <KeyForm provider="drex" providerName="Drex" variant={variant} submitLabel={t("Save and continue")} onSaved={next} />}
          </>
        )}

        {step === 1 && (
          <>
            <p>{t("Choose the provider that evaluates evidence for connections.")}</p>
            <label className="field">
              {t("System Two provider")}
              <select value={language} disabled={busy} onChange={(event) => setLanguage(event.target.value === "opencode" ? "opencode" : SETUP_PROVIDER)}>
                <option value={SETUP_PROVIDER}>{provider(SETUP_PROVIDER)?.name}</option>
                <option value="opencode">OpenCode Go</option>
              </select>
            </label>
            {configured(language) && language === "opencode" && currentLanguage !== language && (
              <label className="cg2-check"><input type="checkbox" checked={contributorConsent}
                onChange={(event) => setContributorConsent(event.target.checked)} />
                <span>{t("Switch Arthur’s text generation to Muse Spark 1.3 Contributor. Meta may use submitted text and generated outputs to train its models.")}</span>
              </label>
            )}
            {configured(language)
              ? <button type="button" className={`${btn} primary`} disabled={busy || (language === "opencode" && currentLanguage !== language && !contributorConsent)} onClick={() => void perform(async () => {
                if (currentLanguage !== language) await ai.selectLanguageProvider(language, contributorConsent);
                next();
              })}>{t("Continue")}</button>
              : <KeyForm key={language} provider={language} providerName={provider(language)?.name ?? language}
                variant={variant} submitLabel={t("Save key")} />}
          </>
        )}

        {step === 2 && (
          <>
            <p>{t("Choose the embedding model Arthur will use for new projects.")}</p>
            {!configured(SETUP_PROVIDER) && <KeyForm provider={SETUP_PROVIDER} providerName={provider(SETUP_PROVIDER)?.name ?? ""} variant={variant} onSaved={() => setEmbedding(null)} />}
            <GraphEmbeddingFields key={String(configured(SETUP_PROVIDER))} onChange={setEmbedding} initialSelection={embedding} disabled={busy} />
            <button type="button" className={`${btn} primary`} disabled={!embedding || busy} onClick={() => {
              if (embedding) void perform(async () => { await ai.setDefaultGraphEmbedding(embedding); next(); });
            }}>{t("Continue")}</button>
          </>
        )}

        {step === 3 && (
          <>
            <form className="setup-project" onSubmit={finish}>
              <label className="field">
                {t("Project name")}
                <input value={name} onChange={(event) => setName(event.target.value)} maxLength={80} disabled={busy || createdId !== null} autoComplete="off" autoFocus />
              </label>
              <button type="submit" className={`${btn} primary`} disabled={!name.trim() || busy}>{t("Create project")}</button>
            </form>
            {restorable.length > 0 && (
              <div className="ai-actions">
                {restorable.map(({ id, name }) => (
                  <button key={id} type="button" className={`${btn} ghost`} disabled={busy} onClick={() => void perform(async () => {
                    await client.restoreProject(id);
                    await openProject(id);
                  })}>{t("Restore")} {name}</button>
                ))}
              </div>
            )}
          </>
        )}
        {step > 0 && !createdId && <button type="button" className={`${btn} ghost`} disabled={busy} onClick={() => {
          setError(null);
          setStep((value) => value - 1);
        }}>{t("Back")}</button>}
        {error && <p role="alert" className="alert">{error}</p>}
      </div>
    </main>
  );
}
