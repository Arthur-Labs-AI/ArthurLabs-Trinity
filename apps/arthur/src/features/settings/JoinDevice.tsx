import { useState } from "react";
import type { JoinPhase, JoinReason } from "@arthur/contracts";
import { useJoin } from "./use-join";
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

/** Joining another device's group from this one, by pasting the code it shows. */
export function JoinDevice({ onPaired }: { onPaired?: () => void }) {
  const t = useT();
  const join = useJoin(onPaired);
  const { view, busy, problem } = join;
  const [code, setCode] = useState("");
  const [name, setName] = useState(translate("My phone"));
  const live = view.state === "connecting";
  const ended = view.state === "failed" ? (view.reason !== undefined ? JOIN_FAILED[view.reason] : JOIN_FAILED.other) : JOIN_ENDED[view.state];
  return (
    <section aria-labelledby="join-device-heading" className="add-device">
      <h4 id="join-device-heading">{translate(JOIN_HEADING)}</h4>
      {view.state === "paired" ? null : live ? (
        <p className="note">{translate(JOIN_WAITING)}</p>
      ) : (
        <>
          <p className="note">{translate(JOIN_INTRO)}</p>
          <label>
            {t("Code from the other device")}
            <textarea aria-label={t("Code from the other device")} rows={4} value={code} spellCheck={false} autoCapitalize="off" autoCorrect="off" onChange={(event) => setCode(event.target.value)} />
          </label>
          <label>
            {t("Name for this device")}
            <input type="text" aria-label={t("Name for this device")} maxLength={JOIN_NAME_LIMIT} value={name} onChange={(event) => setName(event.target.value)} />
          </label>
        </>
      )}
      {ended !== undefined && <p role="status">{ended}</p>}
      {problem !== null && (
        <p role="alert" className="alert">
          {problem}
        </p>
      )}
      {view.state === "paired" ? null : (
        <p>
          {live ? (
            <button type="button" className="btn" disabled={busy} onClick={() => void join.cancel()}>
              {t("Cancel")}
            </button>
          ) : (
            <button type="button" className="btn" disabled={busy || code.trim().length === 0} onClick={() => void join.join(code, name)}>
              {view.state === "idle" ? translate("Join") : translate("Try again")}
            </button>
          )}
        </p>
      )}
    </section>
  );
}
