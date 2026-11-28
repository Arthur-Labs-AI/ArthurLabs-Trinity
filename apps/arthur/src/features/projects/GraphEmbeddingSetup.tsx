import { graphEmbeddingDisclosure } from "../../i18n/graph-analysis-text";
import { useEffect, useState, type FormEvent } from "react";
import type { GraphEmbeddingOption, GraphEmbeddingSelection, Project, ProjectEmbedding } from "@arthur/contracts";
import { useArthurClient } from "../../hooks/use-arthur-client";
import { useProjects } from "./projects-context";
import { translate, useT } from "../../i18n";
import "./projects.css";

export function GraphEmbeddingFields({ onChange, disabled }: {
  onChange: (selection: GraphEmbeddingSelection | null) => void;
  disabled?: boolean;
}) {
  const t = useT();
  const client = useArthurClient();
  const [options, setOptions] = useState<GraphEmbeddingOption[] | null>(null);
  const [error, setError] = useState(false);
  const [checks, setChecks] = useState(0);
  const [id, setId] = useState("");
  const [confirmed, setConfirmed] = useState(false);
  const [consent, setConsent] = useState(false);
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
                  <span>{t("Allow cloud embeddings for this project on this device")}</span>
                </label>
              )}
              <label className="cg2-check">
                <input type="checkbox" checked={confirmed} onChange={(event) => {
                  setConfirmed(event.target.checked);
                  update(option, event.target.checked, consent);
                }} />
                <span>{t("I understand this project’s embedding model cannot be changed")}</span>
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
  const [selection, setSelection] = useState<GraphEmbeddingSelection | null>(null);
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

  function initialize(event: FormEvent) {
    event.preventDefault();
    if (selection) void run(() => client.initializeInboxGraph(selection));
  }

  return (
    <section className="cg2-setup" aria-label={t("Graph setup")}>
      {config === undefined && !error && <p role="status">{t("Loading Graph settings…")}</p>}
      {config === null && project.isInbox && (
        <form onSubmit={initialize} className="cg2-setup">
          <p>{t("Inbox Graph setup is paused until you select a model. You can keep using Inbox.")}</p>
          <GraphEmbeddingFields onChange={setSelection} disabled={busy} />
          <button type="submit" className="btn" disabled={!selection || busy}>{t("Lock Inbox model")}</button>
        </form>
      )}
      {config === null && !project.isInbox && <p>{t("This project uses the original Graph setup.")}</p>}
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
