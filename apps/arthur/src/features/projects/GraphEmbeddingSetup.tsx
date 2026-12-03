import { graphEmbeddingDisclosure } from "../../i18n/graph-analysis-text";
import { useEffect, useState } from "react";
import type { GraphEmbeddingOption, GraphEmbeddingSelection, Project, ProjectEmbedding } from "@arthur/contracts";
import { useAiConfig } from "../setup/ai-config-context";
import { useArthurClient } from "../../hooks/use-arthur-client";
import { useProjects } from "./projects-context";
import { translate, useT } from "../../i18n";
import "./projects.css";

export function GraphEmbeddingFields({ onChange, disabled, initialSelection }: {
  onChange: (selection: GraphEmbeddingSelection | null) => void;
  disabled?: boolean;
  initialSelection?: GraphEmbeddingSelection | null;
}) {
  const t = useT();
  const client = useArthurClient();
  const [options, setOptions] = useState<GraphEmbeddingOption[] | null>(null);
  const [error, setError] = useState(false);
  const [checks, setChecks] = useState(0);
  const [id, setId] = useState(initialSelection?.optionId ?? "");
  const [confirmed, setConfirmed] = useState(initialSelection?.confirmed ?? false);
  const [consent, setConsent] = useState(initialSelection?.cloudConsent ?? false);
  const option = options?.find((model) => model.id === id);

  useEffect(() => {
    let active = true;
    void client.listGraphEmbeddingOptions().then((models) => {
      if (active) setOptions(models);
    }, () => {
      if (active) setError(true);
    });
    return () => { active = false; };
  }, [client, checks]);

  function update(next: GraphEmbeddingOption | undefined, locked: boolean, allowed: boolean) {
    const ready = next && (next.availability === "available" || next.availability === "unchecked");
    onChange(ready && locked && (next.mode === "local" || allowed)
      ? { optionId: next.id, confirmed: true, cloudConsent: next.mode === "cloud" && allowed }
      : null);
  }

  return (
    <fieldset className="cg2-fields" disabled={disabled}>
      <legend>{t("Cognitive Graph embedding model")}</legend>
      <p>{t("Embeddings represent ideas as numbers so Arthur can find possible connections within this project.")}</p>
      {error ? <p role="alert">{t("Embedding model options could not be loaded.")}</p> : options === null ? (
        <p role="status">{t("Loading embedding models…")}</p>
      ) : (
        <>
          <label className="field">
            {t("Embedding model")}
            <select value={id} onChange={(event) => {
              setId(event.target.value);
              setConfirmed(false);
              setConsent(false);
              onChange(null);
            }}>
              <option value="">{t("Choose a model")}</option>
              {options.map((model) => (
                <option key={model.id} value={model.id}>
                  {model.label} · {model.mode === "local" ? t("Local") : t("Cloud")}
                </option>
              ))}
            </select>
          </label>
          {option && (
            <>
              <p>{option.mode === "local"
                ? t("Local embeddings are generated on this computer, without an embedding API key.")
                : graphEmbeddingDisclosure(false)}</p>
              <p>{translate("{count} dimensions", { count: option.dimensions })}</p>
              {disabled && option.bundled && option.availability === "unchecked" && (
                <p role="status">{t("Verifying the local embedding model…")}</p>
              )}
              {option.availability === "unsupported" && <p role="status">{t("This installation has no supported runtime for this model.")}</p>}
              {option.availability === "notConfigured" && option.mode === "cloud" && <p role="status">{t("Add the provider credential in AI settings, then reopen this form.")}</p>}
              {option.bundled && (option.availability === "notConfigured" || option.availability === "unavailable") && (
                <p role="status">{t("The bundled embedding model could not be loaded. Reinstall Arthur Studio to restore the model.")}</p>
              )}
              {option.mode === "local" && !option.bundled && (option.availability === "unreachable" || option.availability === "notConfigured" || option.availability === "unavailable") && (
                <>
                  <p role="status">{t("Start Ollama on this computer and run")} <code>ollama pull qwen3-embedding:0.6b</code>.</p>
                  <button type="button" className="btn" onClick={() => {
                    setOptions(null);
                    setError(false);
                    setConfirmed(false);
                    onChange(null);
                    setChecks((count) => count + 1);
                  }}>{t("Check again")}</button>
                </>
              )}
              {option.availability !== "available" && option.availability !== "unchecked" &&
                option.availability !== "unsupported" && option.availability !== "notConfigured" &&
                option.mode === "cloud" &&
                <p role="status">{t("This embedding model is unavailable.")}</p>}
              {option.mode === "cloud" && (
                <label className="cg2-check">
                  <input type="checkbox" checked={consent} onChange={(event) => {
                    setConsent(event.target.checked);
                    update(option, confirmed, event.target.checked);
                  }} />
                  <span>{t("Allow cloud embeddings for new projects on this device")}</span>
                </label>
              )}
              <label className="cg2-check">
                <input type="checkbox" checked={confirmed} onChange={(event) => {
                  setConfirmed(event.target.checked);
                  update(option, event.target.checked, consent);
                }} />
                <span>{t("I understand existing projects keep their embedding model")}</span>
              </label>
            </>
          )}
        </>
      )}
    </fieldset>
  );
}

export function GraphEmbeddingSetup({ project, onClose }: { project: Project; onClose: () => void }) {
  const t = useT();
  const client = useArthurClient();
  const { reloadAll } = useProjects();
  const [config, setConfig] = useState<ProjectEmbedding | null | undefined>(undefined);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let active = true;
    void client.getGraphEmbedding(project.id).then((value) => {
      if (active) setConfig(value);
    }, (failure: unknown) => {
      if (active) setError(failure instanceof Error ? failure.message : t("Graph settings could not be loaded."));
    });
    return () => { active = false; };
  }, [client, project.id, t]);

  async function run(action: () => Promise<ProjectEmbedding>) {
    if (busy) return;
    setBusy(true);
    setError(null);
    try {
      setConfig(await action());
      await reloadAll();
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : t("Graph settings could not be saved."));
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="cg2-setup" aria-label={t("Graph setup")}>
      {config === undefined && !error && <p role="status">{t("Loading Graph settings…")}</p>}
      {config === null && <p>{t("This project has no embedding model.")}</p>}
      {config && (
        <>
          <p><strong>{config.identity.model}</strong> · {t("Locked")}</p>
          {config.identity.mode === "local" && <p>{t("Local embeddings · runs on this computer")}</p>}
          <p>{config.initialization === "paused" ? t("Graph setup is paused on this device.") : t("Model selected. Indexing is pending.")}</p>
          {config.identity.mode === "cloud" && (
            <>
              {!config.cloudConsent && <p>{graphEmbeddingDisclosure(true)}</p>}
              <button type="button" className="btn" disabled={busy} onClick={() => {
                void run(() => client.setGraphEmbeddingConsent(project.id, !config.cloudConsent));
              }}>
                {config.cloudConsent ? t("Revoke cloud embedding permission") : t("Allow cloud embeddings on this device")}
              </button>
            </>
          )}
        </>
      )}
      {error && <p role="alert">{error}</p>}
      <button type="button" className="btn ghost" onClick={onClose}>{t("Back")}</button>
    </section>
  );
}


export function DefaultGraphEmbedding() {
  const t = useT();
  const ai = useAiConfig();
  const [editing, setEditing] = useState(false);
  const [selection, setSelection] = useState<GraphEmbeddingSelection | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);
  const configured = Boolean(ai.config?.defaultGraphEmbedding);

  async function save() {
    if (!selection || busy) return;
    setBusy(true);
    setError(null);
    try {
      await ai.setDefaultGraphEmbedding(selection);
      setEditing(false);
      setSelection(null);
      setSaved(true);
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : t("Graph settings could not be saved."));
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="ai-provider-group" aria-labelledby="ai-default-embedding">
      <h4 id="ai-default-embedding">{t("Embeddings")}</h4>
      <p>{t("New projects use this model. Existing projects keep their model.")}</p>
      {editing ? (
        <>
          <GraphEmbeddingFields onChange={setSelection} initialSelection={ai.config?.defaultGraphEmbedding} disabled={busy} />
          <div className="ai-actions">
            <button type="button" className="btn primary" disabled={!selection || busy} onClick={() => void save()}>{t("Save changes")}</button>
            <button type="button" className="btn ghost" disabled={busy} onClick={() => {
              setEditing(false);
              setError(null);
              setSelection(null);
            }}>{t("Cancel")}</button>
          </div>
        </>
      ) : (
        <div className="ai-actions">
          <button type="button" className="btn" onClick={() => { setEditing(true); setSaved(false); }}>
            {configured ? t("Change default embedding model") : t("Choose default embedding model")}
          </button>
        </div>
      )}
      {saved && <p role="status">{t("Default embedding model saved.")}</p>}
      {error && <p role="alert">{error}</p>}
    </section>
  );
}
