import type { PairingPhase } from "@arthur/contracts";
import { usePairing } from "./use-pairing";
import { groupFingerprint } from "./fingerprint";
import { useT, translate, msg, lazyMessages } from "../../i18n";

export const ADD_DEVICE_HEADING = msg("Add a device");
export const ADD_DEVICE_INTRO = msg("Show a code here, then enter it on the other device. The code works once and only for five minutes.");
export const ADD_DEVICE_WAITING = msg("Enter this code on the new device. This computer is waiting for it.");
export const ADD_DEVICE_APPROVE_NOTE = msg("Approve only if you just started adding this device yourself. The name below is what the device calls itself.");
export const ADD_DEVICE_ENDED: Partial<Record<PairingPhase, string>> = lazyMessages({
  paired: msg("The device was added."),
  rejected: msg("You refused that device. Nothing was shared."),
  expired: msg("The code ran out. Start again for a new one."),
  cancelled: msg("Adding a device was cancelled. The code no longer works."),
  closed: msg("Too many wrong tries, so the code was closed. Start again for a new one."),
});

/** m:ss for the countdown. */
export const clock = (seconds: number): string => `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;

/** Adding another device from this one. Shown only when native says it is available. */
export function AddDevice({ onPaired }: { onPaired?: () => void }) {
  const t = useT();
  const pairing = usePairing(onPaired);
  const { view, busy, problem } = pairing;
  const live = view.state === "waiting" || view.state === "approval";
  return (
    <section aria-labelledby="add-device-heading" className="add-device">
      <h4 id="add-device-heading">{translate(ADD_DEVICE_HEADING)}</h4>
      {!live && <p className="note">{translate(ADD_DEVICE_INTRO)}</p>}
      {view.state === "waiting" && view.code !== undefined && (
        <>
          <p className="note">{translate(ADD_DEVICE_WAITING)}</p>
          <textarea readOnly aria-label={t("Pairing code")} rows={3} value={view.code} onFocus={(event) => event.currentTarget.select()} />
          <p role="timer" className="note">
            {t("Expires in")} {clock(view.secondsLeft ?? 0)}
          </p>
        </>
      )}
      {view.state === "approval" && view.pending !== undefined && (
        <div role="group" aria-label={t("Approve this device")}>
          <p className="note">{translate(ADD_DEVICE_APPROVE_NOTE)}</p>
          <dl className="kv">
            <dt>{t("Name")}</dt>
            <dd>{view.pending.name}</dd>
            <dt>{t("Key fingerprint")}</dt>
            <dd>{groupFingerprint(view.pending.fingerprint)}</dd>
          </dl>
          <p role="timer" className="note">
            {t("Expires in")} {clock(view.secondsLeft ?? 0)}
          </p>
          <button type="button" className="btn" disabled={busy} onClick={() => void pairing.decide(true)}>
            {t("Approve")}
          </button>{" "}
          <button type="button" className="btn" disabled={busy} onClick={() => void pairing.decide(false)}>
            {t("Refuse")}
          </button>
        </div>
      )}
      {!live && ADD_DEVICE_ENDED[view.state] !== undefined && <p role="status">{ADD_DEVICE_ENDED[view.state]}</p>}
      {problem !== null && (
        <p role="alert" className="alert">
          {problem}
        </p>
      )}
      <p>
        {live ? (
          <button type="button" className="btn" disabled={busy} onClick={() => void pairing.cancel()}>
            {t("Cancel")}
          </button>
        ) : (
          <button type="button" className="btn" disabled={busy} onClick={() => void pairing.start()}>
            {view.state === "idle" ? translate("Add a device") : translate("Add another device")}
          </button>
        )}
      </p>
    </section>
  );
}
