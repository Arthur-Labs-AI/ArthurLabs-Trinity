import { useCallback, useEffect, useState } from "react";
import type { ArthurClient, SentryRequest, SentryState } from "../../client/arthur-client";
import { useArthurClient } from "../../hooks/use-arthur-client";
import "./studio.css";
import { useT, translate, msg, lazyMessages } from "../../i18n";

type Sentry = NonNullable<ArthurClient["sentrySetup"]>;
type Perform = (request: SentryRequest) => Promise<boolean>;

// Names come from the native layer; only the ones that are phrases need translating.
const PHRASES: Record<string, string> = lazyMessages({ "Claude sign-in token": msg("Claude sign-in token") });

function KeyRow({ entry, busy, perform }: { entry: SentryState["keys"][number]; busy: boolean; perform: Perform }) {
  const t = useT();
  const [value, setValue] = useState("");
  const [confirming, setConfirming] = useState(false);
  const name = PHRASES[entry.label] ?? entry.label;
  const stored = entry.configured || entry.unreadable;
  return (
    <fieldset className="studio-sentry-row" aria-label={name} disabled={busy}>
      <div className="studio-sentry-row-title">
        <strong>{name}</strong>
        <span>{entry.unreadable ? translate("Sentry can't read it. Enter it again.") : entry.configured ? translate("Saved in Sentry") : translate("Not set")}</span>
      </div>
      <form onSubmit={(event) => {
        event.preventDefault();
        if (value.trim()) void perform({ kind: "setKey", name: entry.name, value }).then((saved) => { if (saved) setValue(""); });
      }}>
        <input type="password" aria-label={t("Key")} placeholder={stored ? translate("Enter a new key to replace it") : translate("Paste the key")}
          value={value} autoComplete="off" spellCheck={false} onChange={(event) => setValue(event.target.value)} />
        <button type="submit" className="btn" disabled={!value.trim()}>{t("Save key")}</button>
        {stored && (confirming ? (
          <>
            <button type="button" className="btn" onClick={() => { setConfirming(false); void perform({ kind: "clearKey", name: entry.name }); }}>{t("Confirm removal")}</button>
            <button type="button" className="btn" onClick={() => setConfirming(false)}>{t("Cancel")}</button>
          </>
        ) : <button type="button" className="btn" onClick={() => setConfirming(true)}>{t("Remove key")}</button>)}
      </form>
    </fieldset>
  );
}

function AgentRow({ agent, busy, perform }: { agent: SentryState["agents"][number]; busy: boolean; perform: Perform }) {
  const t = useT();
  const [model, setModel] = useState(agent.model ?? "");
  const name = agent.label;
  const levels = ["default", ...agent.levels];
  if (!levels.includes(agent.effort)) levels.push(agent.effort);
  return (
    <fieldset className="studio-sentry-row" aria-label={name} disabled={busy}>
      <div className="studio-sentry-row-title"><strong>{name}</strong></div>
      <form onSubmit={(event) => {
        event.preventDefault();
        if (model.trim()) void perform({ kind: "setModel", agent: agent.id, model: model.trim() });
      }}>
        <input aria-label={t("Model")} placeholder={t("Sentry's default model")} value={model} spellCheck={false}
          onChange={(event) => setModel(event.target.value)} />
        <button type="submit" className="btn" disabled={!model.trim() || model.trim() === agent.model}>{t("Save model")}</button>
        <select aria-label={t("Reasoning")} value={agent.effort}
          onChange={(event) => void perform({ kind: "setEffort", agent: agent.id, level: event.target.value })}>
          {levels.map((level) => <option key={level} value={level}>{level === "default" ? translate("Default reasoning") : level}</option>)}
        </select>
      </form>
    </fieldset>
  );
}

function SentryPage({ sentry }: { sentry: Sentry }) {
  const t = useT();
  const [data, setData] = useState<SentryState | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const perform: Perform = useCallback(async (request) => {
    setBusy(true);
    setError("");
    try {
      setData(await sentry(request));
      return true;
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : translate("Sentry couldn't complete that."));
      return false;
    } finally {
      setBusy(false);
    }
  }, [sentry]);

  useEffect(() => { void perform({ kind: "load" }); }, [perform]);

  return (
    <div className="studio studio-sentry-setup">
      <header className="studio-header"><h1>{t("Sentry models")}</h1></header>
      <p>{t("Keys are sent to the Sentry app on this computer and stored there. Arthur doesn't keep them and can't read them back.")}</p>
      {error && <p className="studio-error" role="alert">{error}</p>}
      {busy && <p role="status">{t("Talking to Sentry…")}</p>}
      {data && !data.installed && <p>{t("Sentry isn't installed. Install Sentry, then open this page again.")}</p>}
      {data?.installed && !data.running && <p>{t("Sentry isn't open.")}</p>}
      {(!data?.running) && (
        <div className="studio-actions">
          {data?.installed && <button type="button" className="btn primary" disabled={busy} onClick={() => void perform({ kind: "open" })}>{t("Open Sentry")}</button>}
          <button type="button" className="btn" disabled={busy} onClick={() => void perform({ kind: "load" })}>{t("Check again")}</button>
        </div>
      )}
      {data?.running && (
        <>
          <h3>{t("Keys")}</h3>
          {data.keys.map((entry) => <KeyRow key={entry.name} entry={entry} busy={busy} perform={perform} />)}
          <h3>{t("Agent models")}</h3>
          {data.agents.map((agent) => <AgentRow key={`${agent.id}:${agent.model ?? ""}`} agent={agent} busy={busy} perform={perform} />)}
        </>
      )}
    </div>
  );
}

export function SentrySetup() {
  const { sentrySetup } = useArthurClient();
  return sentrySetup ? <SentryPage sentry={sentrySetup} /> : null;
}
