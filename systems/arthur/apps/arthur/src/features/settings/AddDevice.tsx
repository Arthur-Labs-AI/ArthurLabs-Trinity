import type { PairingPhase } from "@arthur/contracts";
import qrcode from "qrcode-generator";
import { useMemo } from "react";
import { usePairing } from "./use-pairing";
import { groupFingerprint } from "./fingerprint";
import { useT, translate, msg, lazyMessages } from "../../i18n";

export const ADD_DEVICE_HEADING = msg("Add a device");
export const ADD_DEVICE_INTRO = msg("Pair your phone on the same Wi-Fi to bring its captures into Arthur.");
export const ADD_DEVICE_WAITING = msg("Open Sync on your phone and choose Scan QR code. You can also enter the code manually.");
export const ADD_DEVICE_APPROVE_NOTE = msg("Approve only if you started pairing on that device and its fingerprint matches.");
export const ADD_DEVICE_ENDED: Partial<Record<PairingPhase, string>> = lazyMessages({
  paired: msg("The device was added."),
  rejected: msg("You refused that device. Nothing was shared."),
  expired: msg("The code ran out. Start again for a new one."),
  cancelled: msg("Adding a device was cancelled. The code no longer works."),
  closed: msg("Too many wrong tries, so the code was closed. Start again for a new one."),
});

/** m:ss for the countdown. */
export const clock = (seconds: number): string => `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;

function PairingCode({ code }: { code: string }) {
  const t = useT();
  const image = useMemo(() => {
    try {
      const qr = qrcode(0, "M");
      qr.addData(code, "Alphanumeric");
      qr.make();
      return qr.createDataURL(5);
    } catch {
      return null;
    }
  }, [code]);

  return (
    <div className="pairing-code">
      {image && <img className="pairing-qr" src={image} alt={t("Pairing QR code")} />}
      <details open={image === null || undefined}>
        <summary>{t("Show text code")}</summary>
        <textarea readOnly aria-label={t("Pairing code")} rows={3} value={code} onFocus={(event) => event.currentTarget.select()} />
      </details>
    </div>
  );
}

/** Adding another device from this one. Shown only when native says it is available. */
export function AddDevice({ onPaired, hasPeers = false }: { onPaired?: () => void; hasPeers?: boolean }) {
  const t = useT();
  const pairing = usePairing(onPaired);
  const { view, busy, problem } = pairing;
  const live = view.state === "waiting" || view.state === "approval";
  return (
    <section aria-label={translate(ADD_DEVICE_HEADING)} className="sync-invite" data-live={live}>
      {!live && !hasPeers && (
        <div className="sync-invite-intro">
          <h4>{t("No devices paired")}</h4>
          <p className="note">{translate(ADD_DEVICE_INTRO)}</p>
        </div>
      )}
      {view.state === "waiting" && view.code !== undefined && (
        <div className="sync-invite-code">
          <PairingCode code={view.code} />
          <div>
            <h4>{t("Pair your phone")}</h4>
            <p className="note">{translate(ADD_DEVICE_WAITING)}</p>
            <p role="timer" className="sync-timer">{t("Expires in")} {clock(view.secondsLeft ?? 0)}</p>
          </div>
        </div>
      )}
      {view.state === "approval" && view.pending !== undefined && (
        <div role="group" aria-label={t("Approve this device")}>
          <h4>{t("Approve this device")}</h4>
          <p className="sync-device-name">{view.pending.name}</p>
          <p className="note">{t("Key fingerprint")} <code>{groupFingerprint(view.pending.fingerprint)}</code></p>
          <p className="note">{translate(ADD_DEVICE_APPROVE_NOTE)}</p>
          <p role="timer" className="sync-timer">{t("Expires in")} {clock(view.secondsLeft ?? 0)}</p>
          <div className="sync-actions">
            <button type="button" className="btn primary" disabled={busy} onClick={() => void pairing.decide(true)}>{t("Approve")}</button>
            <button type="button" className="btn" disabled={busy} onClick={() => void pairing.decide(false)}>{t("Refuse")}</button>
          </div>
        </div>
      )}
      {!live && ADD_DEVICE_ENDED[view.state] !== undefined && <p role="status">{ADD_DEVICE_ENDED[view.state]}</p>}
      {problem !== null && (
        <p role="alert" className="alert">
          {problem}
        </p>
      )}
      <div className="sync-actions">
        {live ? (
          <button type="button" className="btn" disabled={busy} onClick={() => void pairing.cancel()}>
            {t("Cancel")}
          </button>
        ) : (
          <button type="button" className={hasPeers ? "btn" : "btn primary"} disabled={busy} onClick={() => void pairing.start()}>
            {view.state === "idle" && !hasPeers ? t("Add a device") : t("Add another device")}
          </button>
        )}
      </div>
    </section>
  );
}
