import type { PairingPhase } from "@arthur/contracts";
import { usePairing } from "./use-pairing";

export const ADD_DEVICE_HEADING = "Add a device";
export const ADD_DEVICE_INTRO = "Show a code here, then enter it on the other device. The code works once and only for five minutes.";
export const ADD_DEVICE_WAITING = "Enter this code on the new device. This computer is waiting for it.";
export const ADD_DEVICE_APPROVE_NOTE = "Approve only if you just started adding this device yourself. The name below is what the device calls itself.";
export const ADD_DEVICE_ENDED: Partial<Record<PairingPhase, string>> = {
  paired: "The device was added.",
  rejected: "You refused that device. Nothing was shared.",
  expired: "The code ran out. Start again for a new one.",
  cancelled: "Adding a device was cancelled. The code no longer works.",
  closed: "Too many wrong tries, so the code was closed. Start again for a new one.",
};

/** m:ss for the countdown. */
export const clock = (seconds: number): string => `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;

/** The fingerprint in groups of four, easier to compare by eye. */
const grouped = (fingerprint: string): string => fingerprint.replace(/(.{4})/g, "$1 ").trim();

/** Adding another device from this one. Shown only when native says it is available. */
export function AddDevice({ onPaired }: { onPaired?: () => void }) {
  const pairing = usePairing(onPaired);
  const { view, busy, problem } = pairing;
  const live = view.state === "waiting" || view.state === "approval";
  return (
    <section aria-labelledby="add-device-heading" className="add-device">
      <h4 id="add-device-heading">{ADD_DEVICE_HEADING}</h4>
      {!live && <p className="note">{ADD_DEVICE_INTRO}</p>}
      {view.state === "waiting" && view.code !== undefined && (
        <>
          <p className="note">{ADD_DEVICE_WAITING}</p>
          <textarea readOnly aria-label="Pairing code" rows={3} value={view.code} onFocus={(event) => event.currentTarget.select()} />
          <p role="timer" className="note">
            Expires in {clock(view.secondsLeft ?? 0)}
          </p>
        </>
      )}
      {view.state === "approval" && view.pending !== undefined && (
        <div role="group" aria-label="Approve this device">
          <p className="note">{ADD_DEVICE_APPROVE_NOTE}</p>
          <dl className="kv">
            <dt>Name</dt>
            <dd>{view.pending.name}</dd>
            <dt>Key fingerprint</dt>
            <dd>{grouped(view.pending.fingerprint)}</dd>
          </dl>
          <p role="timer" className="note">
            Expires in {clock(view.secondsLeft ?? 0)}
          </p>
          <button type="button" disabled={busy} onClick={() => void pairing.decide(true)}>
            Approve
          </button>{" "}
          <button type="button" disabled={busy} onClick={() => void pairing.decide(false)}>
            Refuse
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
          <button type="button" disabled={busy} onClick={() => void pairing.cancel()}>
            Cancel
          </button>
        ) : (
          <button type="button" disabled={busy} onClick={() => void pairing.start()}>
            {view.state === "idle" ? "Add a device" : "Add another device"}
          </button>
        )}
      </p>
    </section>
  );
}
