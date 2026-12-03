import { useState } from "react";
import { useSemanticRecall } from "./use-semantic-recall";
import "./recall.css";
import { useT, translate } from "../../i18n";

/**
 * The one place semantic Recall is switched on or off. It is a setting, not a prompt: Ask Arthur never interrupts a question to
 * ask for it, and it works fully without it (matching the words of your ideas). The wording says exactly what leaves the device
 * and what stays on it.
 */
export function SemanticRecallSettings({ variant }: { variant: "desktop" | "mobile" }) {
  const t = useT();
  const semantic = useSemanticRecall();
  const [confirming, setConfirming] = useState(false);
  const button = variant === "mobile" ? "m-pbtn" : "btn";
  const value = semantic.value;
  const stored = value?.storedVectorsAllKeys ?? 0;

  return (
    <div className="sr" data-variant={variant}>
      <p>
        {t("Ask Arthur always finds ideas by the words you used. Semantic Recall also finds ideas that mean the same thing in different words. It is off until you turn it on.")}
      </p>

      {semantic.status === "loading" && <p role="status">{t("Reading the setting…")}</p>}
      {semantic.status === "error" && (
        <p role="alert" className={variant === "mobile" ? "m-note-block err" : "alert"}>
          {t("Could not read the semantic Recall setting:")} {semantic.error}
        </p>
      )}

      {value && (
        <>
          <label className="sr-toggle">
            <input type="checkbox" role="switch" checked={value.enabled} disabled={semantic.busy} onChange={(event) => void semantic.setEnabled(event.target.checked)} />
            <span>{t("Use semantic Recall")}</span>
            <b className="sr-onoff">{value.enabled ? "On" : translate("Off")}</b>
          </label>
          {value.settingsCorrupt && <p role="alert">{t("The saved preference couldn’t be read, so semantic Recall stays off until you choose again.")}</p>}
          {value.enabled && (
            <p className="sr-state" role="status">
              {value.pendingObjects > 0
                ? (value.storedVectors === 1 ? translate("Indexing: 1 idea done, {pendingObjects} waiting.", { pendingObjects: value.pendingObjects }) : translate("Indexing: {storedVectors} ideas done, {pendingObjects} waiting.", { storedVectors: value.storedVectors, pendingObjects: value.pendingObjects }))
                : (value.storedVectors === 1 ? translate("1 idea is indexed on this device.") : translate("{storedVectors} ideas are indexed on this device.", { storedVectors: value.storedVectors }))}
            </p>
          )}
          {!value.enabled && stored > 0 && <p className="sr-state">{stored === 1 ? translate("1 stored vector is kept on this device but ignored while this is off.") : translate("{stored} stored vectors are kept on this device but ignored while this is off.", { stored: stored })}</p>}
        </>
      )}

      <ul className="sr-list">
        <li>{t("Turning it on sends the text of your ideas, and of the questions you ask, to the embedding service this app is set up to use.")}</li>
        <li>{t("The index built from that text stays on this device.")}</li>
        <li>{t("Turning it off stops new embedding requests straight away. The stored index is kept but ignored.")}</li>
        <li>{t("Deleting the index removes it from this device. Your knowledge is not touched, and Ask Arthur keeps working.")}</li>
      </ul>

      {semantic.error && semantic.status !== "error" && (
        <p role="alert" className={variant === "mobile" ? "m-note-block err" : "alert"}>
          {semantic.error}
        </p>
      )}
      {semantic.notice && <p role="status">{semantic.notice}</p>}

      <div className="sr-actions">
        {!confirming ? (
          <button type="button" className={button} disabled={semantic.busy || stored === 0} onClick={() => setConfirming(true)}>
            {t("Delete semantic index")}
          </button>
        ) : (
          <>
            <button
              type="button"
              className={button}
              disabled={semantic.busy}
              onClick={() => {
                setConfirming(false);
                void semantic.purge();
              }}
            >
              {t("Delete")} {stored} {stored === 1 ? translate("vector") : translate("vectors")}
            </button>
            <button type="button" className={variant === "mobile" ? "m-pbtn ghost" : "btn ghost"} onClick={() => setConfirming(false)}>
              {t("Keep")}
            </button>
          </>
        )}
      </div>
    </div>
  );
}
