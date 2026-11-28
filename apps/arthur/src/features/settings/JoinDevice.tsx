import { useState } from "react";
import type { JoinPhase, JoinReason } from "@arthur/contracts";
import { useJoin } from "./use-join";
import { PairingScanFrame, usePairingScanner } from "./PairingScanner";
import { useArthurClient } from "../../hooks/use-arthur-client";
import { Icon } from "../../components/icons";
import { useT, translate, msg, lazyMessages } from "../../i18n";

export const JOIN_HEADING = msg("Join another device");
export const JOIN_INTRO = msg("On the other device, open Settings and choose Add a device. Paste the code it shows here, give this device a name and join. The code works once and only for five minutes. Both devices must be on the same network.");
export const JOIN_WAITING = msg("Waiting. Approve this device on the other one. Nothing is shared until you do.");
export const JOIN_ENDED: Partial<Record<JoinPhase, string>> = lazyMessages({
  paired: msg("This device joined. Nothing is shared between devices yet."),
  rejected: msg("The other device refused. Nothing was shared."),
  cancelled: msg("Joining was cancelled."),
});
export const JOIN_FAILED: Record<JoinReason, string> = lazyMessages({
  unreachable: msg("The other device could not be reached. Check that both are on the same network and that its code is still showing, then try again."),
  trust: msg("The device that answered is not the one the code came from, so nothing was joined. Start again with a new code."),
  expired: msg("The code ran out, or nothing answered in time. Ask the other device for a new code."),
  other: msg("Joining did not work. Ask the other device for a new code and try again."),
});
export const JOIN_NAME_LIMIT = 48;

/** Joining another device's group from its scanned or pasted invitation. */
export function JoinDevice({ onPaired }: { onPaired?: () => void }) {
  const t = useT();
  const client = useArthurClient();
  const join = useJoin(onPaired);
  const { view, busy, problem } = join;
  const [code, setCode] = useState("");
  const [name, setName] = useState(translate("My phone"));
  const [manual, setManual] = useState(false);
  const [scanned, setScanned] = useState(false);
  const [settingsFailed, setSettingsFailed] = useState(false);
  const scanner = client.pairingScanner;
  const scan = usePairingScanner(scanner, (value) => {
    setCode(value);
    setScanned(true);
    setManual(false);
  });
  const showManual = !scanner || manual;
  const canEnter = showManual || scanned;
  const scanProblem = scan.problem === "permission" ? t("Allow camera access in Settings, or enter the code manually.")
    : scan.problem === "invalid" ? t("This QR code is not an Arthur pairing code. Try the code shown on your computer.")
    : scan.problem === "timeout" ? t("No pairing code was found. Try scanning again or enter the code manually.")
    : scan.problem === "unavailable" ? t("The camera could not start. Try again or enter the code manually.") : null;
  const live = view.state === "connecting";
  const ended = view.state === "failed" ? (view.reason !== undefined ? JOIN_FAILED[view.reason] : JOIN_FAILED.other) : JOIN_ENDED[view.state];
  return (
    <section aria-labelledby="join-device-heading" className="add-device">
      <h4 id="join-device-heading">{translate(JOIN_HEADING)}</h4>
      {view.state === "paired" ? null : live ? (
        <p className="note">{translate(JOIN_WAITING)}</p>
      ) : (
        <>
          <p className="note">{scanner ? t("On your computer, open Sync and choose Add a device. Keep both devices on the same Wi-Fi.") : translate(JOIN_INTRO)}</p>
          {scanner && (
            <div className="join-scan-actions">
              <button type="button" className={scanned ? "btn" : "btn primary"} disabled={busy || scan.state !== "idle"} onClick={() => {
                setSettingsFailed(false);
                void scan.start();
              }}>
                {scan.state === "permission" ? t("Opening camera…") : scanned ? t("Scan again") : t("Scan QR code")}
              </button>
              <button type="button" className="btn ghost" aria-expanded={showManual} onClick={() => setManual(!manual)}>
                {t("Enter code manually")}
              </button>
            </div>
          )}
          {scan.state === "scanning" && <PairingScanFrame onClose={() => void scan.stop()} />}
          {scanProblem && <p role="alert" className="alert">{scanProblem}</p>}
          {scan.problem === "permission" && (
            <button type="button" className="btn" onClick={() => void client.openAppSettings().catch(() => setSettingsFailed(true))}>
              {t("Open Settings")}
            </button>
          )}
          {settingsFailed && <p role="status">{t("Open your device settings and allow Arthur to use the camera.")}</p>}
          {scanned && !showManual && <p className="join-code-read" role="status"><Icon name="check" /> {t("Pairing code scanned")}</p>}
          {showManual && (
            <label>
              {t("Code from the other device")}
              <textarea aria-label={t("Code from the other device")} rows={4} value={code} spellCheck={false} autoCapitalize="off" autoCorrect="off" onChange={(event) => {
                setCode(event.target.value);
                setScanned(false);
              }} />
            </label>
          )}
          {canEnter && (
            <label>
              {t("Name for this device")}
              <input type="text" aria-label={t("Name for this device")} maxLength={JOIN_NAME_LIMIT} value={name} onChange={(event) => setName(event.target.value)} />
            </label>
          )}
        </>
      )}
      {ended !== undefined && <p role="status">{ended}</p>}
      {problem !== null && (
        <p role="alert" className="alert">
          {problem}
        </p>
      )}
      {view.state === "paired" || (!live && !canEnter) ? null : (
        <p>
          {live ? (
            <button type="button" className="btn" disabled={busy} onClick={() => void join.cancel()}>
              {t("Cancel")}
            </button>
          ) : (
            <button type="button" className={scanner && scanned ? "btn primary" : "btn"} disabled={busy || scan.state !== "idle" || code.trim().length === 0} onClick={() => void join.join(code, name)}>
              {view.state === "idle" ? translate("Join") : translate("Try again")}
            </button>
          )}
        </p>
      )}
    </section>
  );
}
