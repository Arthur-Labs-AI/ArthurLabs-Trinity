import { useState, type FormEvent } from "react";
import type { AiProviderId } from "@arthur/contracts";
import { useAiConfig } from "./ai-config-context";
import { useT, translate } from "../../i18n";
import { providerKeyPlaceholder } from "../../i18n/graph-analysis-text";

/**
 * The one place a credential is typed. It is write-only: the value lives in this input until the native layer has stored it,
 * is cleared straight afterwards (success or not), and is never put in state that outlives the submit, a log, or a URL.
 */
export function KeyForm({ provider, providerName, variant, submitLabel = translate("Save key"), onSaved, onCancel }: { provider: AiProviderId; providerName: string; variant: "desktop" | "mobile"; submitLabel?: string; onSaved?: () => void; onCancel?: () => void }) {
  const t = useT();
  const ai = useAiConfig();
  const [contributorConsent, setContributorConsent] = useState(false);
  const [value, setValue] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (!value.trim() || busy || (provider === "opencode" && !contributorConsent)) return;
    setBusy(true);
    setError(null);
    try {
      await ai.setCredential(provider, value, provider === "opencode" ? contributorConsent : undefined);
      setValue("");
      onSaved?.();
    } catch (failure) {
      setValue("");
      setError(failure instanceof Error ? failure.message : translate("The key could not be saved."));
    } finally {
      setBusy(false);
    }
  };

  const id = `ai-key-${provider}-${variant}`;
  return (
    <form className="ai-key" onSubmit={(event) => void submit(event)}>
      <label htmlFor={id}>{providerName} {t("API key")}</label>
      <input
        id={id}
        type="password"
        value={value}
        onChange={(event) => setValue(event.target.value)}
        autoComplete="off"
        autoCapitalize="none"
        autoCorrect="off"
        spellCheck={false}
        inputMode="text"
        placeholder={providerKeyPlaceholder(provider)}
        disabled={busy}
        data-form-type="other"
      />
      {provider === "opencode" && <label>
        <input type="checkbox" checked={contributorConsent} onChange={(event) => setContributorConsent(event.target.checked)} disabled={busy} />
        {t("Switch Arthur’s text generation to Muse Spark 1.3 Contributor. Meta may use submitted text and generated outputs to train its models.")}
      </label>}
      {error && (
        <p role="alert" className={variant === "mobile" ? "m-note-block err" : "alert"}>
          {error}
        </p>
      )}
      <div className="ai-actions">
        <button type="submit" className={variant === "mobile" ? "m-pbtn primary" : "btn primary"} disabled={busy || !value.trim() || (provider === "opencode" && !contributorConsent)}>
          {busy ? translate("Saving…") : submitLabel}
        </button>
        {onCancel && (
          <button type="button" className={variant === "mobile" ? "m-pbtn ghost" : "btn ghost"} onClick={onCancel} disabled={busy}>
            {t("Cancel")}
          </button>
        )}
      </div>
      <p className="ai-fine">{t("Saved in secure storage on this device. It isn’t shown again, and it is never part of your knowledge, backups or logs.")}</p>
    </form>
  );
}
