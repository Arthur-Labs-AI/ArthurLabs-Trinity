import { useState } from "react";
import type { ConnectionTest, ListenState, SyncRun, SyncRunFailure, TestReason } from "@arthur/contracts";
import { groupFingerprint } from "./fingerprint";
import { usePairedDevices } from "./use-paired-devices";
import { useT, translate, msg, lazyMessages } from "../../i18n";

export const PAIRED_HEADING = msg("Paired devices");
export const PAIRED_INTRO = msg("Compare the key fingerprints: the same device shows the same fingerprint on both screens.");
export const PAIRED_THIS_DEVICE = msg("This device");
export const PAIRED_UNKNOWN_NAME = msg("Paired device");
export const PAIRED_LISTENING: Record<ListenState, string> = lazyMessages({
  on: msg("Listening for your paired devices while this app is open and sync is on."),
  off: msg("Not listening for other devices right now."),
  unavailable: msg("This device could not start listening, so other devices cannot reach it. Another program may be using the port."),
});
export const TEST_FAILED: Record<TestReason, string> = lazyMessages({
  sync_off: msg("Turn on sync first."),
  no_address: msg("This device does not know where the other one is yet. Type its address below (it shows its own address under This device), or test from the other device first."),
  unreachable: msg("Nothing answered. Check that both devices are on the same Wi-Fi network, that Arthur is open on the other one and that its address below is right."),
  not_trusted: msg("Something answered, but it is not that paired device. Nothing was shared."),
  timeout: msg("It connected but did not answer in time. Try again."),
  not_paired: msg("That device is not paired with this one."),
  other: msg("The test did not work. Try again."),
});
export const ADDRESS_HELP = msg("On the other device, its own address is shown under This device. Type it here only if the test cannot find it.");

export const SYNC_SCOPE = msg("For now only new items sync: new captures, ideas and connections. A change to an item both devices already have stays on the device where you made it, and nothing is overwritten.");
/** A device can keep a limited number of received items in all; until the long-history design exists it says so. */
export const receivedLine = (used: number, limit: number): string => translate("{used} of {limit} received items kept on this device.", { used: used, limit: limit });
export const RECEIVED_NEAR = msg("This device is close to the number of received items it can keep. Once it is reached, new items from other devices can no longer be received here.");
export const RECEIVED_FULL = msg("This device has reached the number of received items it can keep, so new items from other devices can no longer be received here. Items made on this device still reach the others.");
export const SYNC_RUNNING = msg("Syncing. Keep both apps open.");
export const SYNC_RUN_FAILED: Record<SyncRunFailure, string> = lazyMessages({
  sync_off: msg("Turn on sync first."),
  not_paired: msg("That device is not paired with this one."),
  no_address: msg("This device does not know where the other one is yet. Type its address below, or press Test connection from the other device first."),
  unreachable: msg("Could not reach the other device, or it stopped the sync. Open Arthur on it, check that both are on the same Wi-Fi, that its address below is right and that it has not reached its limit of received items (shown in its Settings)."),
  not_trusted: msg("Something answered, but it is not that paired device. Nothing was shared."),
  too_large: msg("There was too much to move at once. Press Sync now again to continue."),
  other: msg("The sync did not work. Try again."),
});
export const SYNC_ATTENTION = msg("Something needs a look: a conflict was kept as a separate branch, nothing was overwritten.");

export function describeRun(run: SyncRun): string {
  if (run.state === "running") return translate(SYNC_RUNNING);
  if (run.state === "failed") return SYNC_RUN_FAILED[run.reason ?? "other"];
  if (run.state !== "done") return "";
  const received = run.received ?? 0;
  const sent = run.sent ?? 0;
  const moved = received === 0 && sent === 0 ? translate("Nothing new on either device.") : translate("{received} new here, {sent} sent to the other device.", { received: received, sent: sent });
  return translate("Done. {moved}{p1}", { moved: moved, p1: run.needsAttention === true ? ` ${translate(SYNC_ATTENTION)}` : "" });
}

export const describeTest = (test: ConnectionTest): string =>
  test.result === "ok" ? translate("Connected in {p0} ms. It is the paired device.", { p0: test.millis ?? 0 }) : TEST_FAILED[test.reason ?? "other"];

/** Typing in where another device is, for when it cannot be found by itself. */
function AddressEditor({ current, onSave }: { current: string | undefined; onSave: (address: string) => Promise<string | null> }) {
  const t = useT();
  const [text, setText] = useState(current ?? "");
  const [problem, setProblem] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);
  return (
    <details>
      <summary>{t("Set its address by hand")}</summary>
      <p className="note">{translate(ADDRESS_HELP)}</p>
      <label>
        {t("Address of the other device")}
        <input
          type="text"
          inputMode="decimal"
          aria-label={t("Address of the other device")}
          placeholder="192.168.1.20"
          spellCheck={false}
          autoCapitalize="off"
          autoCorrect="off"
          value={text}
          onChange={(event) => {
            setText(event.target.value);
            setSaved(false);
          }}
        />
      </label>
      <p>
        <button
          type="button"
          className="btn"
          disabled={text.trim().length === 0}
          onClick={() => {
            setProblem(null);
            void onSave(text).then((refused) => {
              setProblem(refused);
              setSaved(refused === null);
            });
          }}
        >
          {t("Save address")}
        </button>
      </p>
      {saved && <p role="status">{t("Saved. Press Test connection to try it.")}</p>}
      {problem !== null && (
        <p role="alert" className="alert">
          {problem}
        </p>
      )}
    </details>
  );
}

export function PairedDevices({ refreshKey, onSynced, onRemoved, onReconnected, variant }: {
  refreshKey: number;
  onSynced?: () => void;
  onRemoved?: () => void;
  onReconnected?: () => void;
  variant: "mobile" | "desktop";
}) {
  const t = useT();
  const [confirming, setConfirming] = useState<string | null>(null);
  const { reconnecting, reconnectProblem, reconnect, removing, remove, view, results, testing, problem, test, saveAddress, syncFor, run, syncing, sync } = usePairedDevices(refreshKey, onSynced);
  if (view === null && problem === null) return null;
  const mobile = variant === "mobile";
  const button = mobile ? "m-pbtn" : "btn";
  const devices = view?.devices ?? [];
  const peers = devices.filter((device) => !device.thisDevice);
  const removedDevices = view?.removed ?? [];
  // `refreshKey` is how many devices the sync status says are paired. With none paired and none removed there is nothing to show.
  const showPaired = refreshKey > 0 || peers.length > 0 || view === null;
  if (!showPaired && removedDevices.length === 0) return null;
  const local = devices.find((device) => device.thisDevice);
  const nearLimit = view !== null && peers.length > 0 && view.receivedLimit > 0 && view.receivedUsed * 10 >= view.receivedLimit * 8;

  const pairedSection = (
    <section aria-labelledby="paired-devices-heading" className={mobile ? "add-device m-sync-peers" : "sync-peers"}>
      <h4 id="paired-devices-heading">{translate(PAIRED_HEADING)}</h4>
      {peers.length > 0 && <p className="note">{t("Open Arthur on both devices and connect them to the same Wi-Fi.")}</p>}
      {nearLimit && view && (
        <p className="note">
          {receivedLine(view.receivedUsed, view.receivedLimit)}{" "}
          {translate(view.receivedUsed >= view.receivedLimit ? RECEIVED_FULL : RECEIVED_NEAR)}
        </p>
      )}
      {view?.listening === "unavailable" && <p className="note">{PAIRED_LISTENING.unavailable}</p>}
      {peers.length > 0 && (
        <ul className="paired-list">
          {peers.map((device) => {
            const result = results[device.fingerprint];
            return (
              <li key={device.fingerprint}>
                <div className="sync-peer-row">
                  <strong>{device.name ?? translate(PAIRED_UNKNOWN_NAME)}</strong>
                  <button type="button" className={`${button} primary`} disabled={syncing || testing !== null || removing !== null} onClick={() => void sync(device.fingerprint)}>
                    {syncing && syncFor === device.fingerprint ? t("Syncing…") : t("Sync now")}
                  </button>
                  <button type="button" className={button} disabled={syncing || testing !== null || removing !== null} onClick={() => setConfirming(device.fingerprint)}>
                    {t("Remove device")}
                  </button>
                </div>
                {confirming === device.fingerprint && (
                  <div role="group" aria-label={t("Remove device")}>
                    <p>{t("Remove {name} from this device? Sync with it will stop here. Already received items will stay. You can reconnect it later.", { name: device.name ?? translate(PAIRED_UNKNOWN_NAME) })}</p>
                    <div className="sync-peer-row">
                      <button type="button" className={button} disabled={removing !== null} onClick={() => setConfirming(null)}>{t("Cancel")}</button>
                      <button type="button" className={button} disabled={syncing || testing !== null || removing !== null} onClick={() => {
                        void remove(device.fingerprint).then((removed) => {
                          if (removed) { setConfirming(null); onRemoved?.(); }
                        });
                      }}>{removing === device.fingerprint ? t("Removing…") : t("Confirm removal")}</button>
                    </div>
                  </div>
                )}
                {run !== null && syncFor === device.fingerprint && (
                  <p role="status" className={run.state === "failed" ? "alert" : undefined}>{describeRun(run)}</p>
                )}
                <details className="sync-device-details">
                  <summary>{t("Connection details")}</summary>
                  <dl className="kv">
                    <dt>{t("Key fingerprint")}</dt>
                    <dd>{groupFingerprint(device.fingerprint)}</dd>
                    {device.address !== undefined && <><dt>{t("Last seen at")}</dt><dd>{device.address}</dd></>}
                  </dl>
                  <button type="button" className={button} disabled={testing !== null || syncing || removing !== null} onClick={() => void test(device.fingerprint)}>
                    {testing === device.fingerprint ? t("Testing…") : t("Test connection")}
                  </button>
                  {result !== undefined && <p role="status" className={result.result === "ok" ? undefined : "alert"}>{describeTest(result)}</p>}
                  <AddressEditor current={device.address} onSave={(address) => saveAddress(device.fingerprint, address)} />
                </details>
              </li>
            );
          })}
        </ul>
      )}
      {local && (
        <details className="sync-device-details">
          <summary>{translate(PAIRED_THIS_DEVICE)}</summary>
          <dl className="kv">
            <dt>{t("Key fingerprint")}</dt>
            <dd>{groupFingerprint(local.fingerprint)}</dd>
            {local.address !== undefined && <><dt>{t("Address")}</dt><dd>{local.address}</dd></>}
          </dl>
        </details>
      )}
      {!mobile && view && (
        <details className="sync-device-details">
          <summary>{t("How sync works")}</summary>
          <p className="note">{translate(SYNC_SCOPE)}</p>
          <p className="note">{translate(PAIRED_INTRO)}</p>
          {!nearLimit && view.receivedLimit > 0 && <p className="note">{receivedLine(view.receivedUsed, view.receivedLimit)}</p>}
          {view.listening !== "unavailable" && <p className="note">{PAIRED_LISTENING[view.listening]}</p>}
        </details>
      )}
      {problem !== null && <p role="alert" className="alert">{problem}</p>}
    </section>
  );
  const removedSection = (
    <section aria-labelledby="removed-devices-heading" className={mobile ? "add-device m-sync-peers" : "sync-peers"}>
      <h4 id="removed-devices-heading">{t("Removed devices")}</h4>
      <p className="note">{t("Reconnecting resumes sync with it on this device. If it was also removed on the other device, reconnect it there too.")}</p>
      <ul className="paired-list">
        {removedDevices.map((device) => (
          <li key={device.fingerprint}>
            <div className="sync-peer-row">
              <strong>{device.name ?? translate(PAIRED_UNKNOWN_NAME)}</strong>
              <button type="button" className={`${button} primary`} disabled={reconnecting !== null} onClick={() => {
                void reconnect(device.fingerprint).then((reconnected) => {
                  if (reconnected) onReconnected?.();
                });
              }}>{reconnecting === device.fingerprint ? t("Reconnecting…") : t("Reconnect")}</button>
            </div>
          </li>
        ))}
      </ul>
      {reconnectProblem !== null && <p role="alert" className="alert">{reconnectProblem}</p>}
    </section>
  );
  return (
    <>
      {showPaired && pairedSection}
      {removedDevices.length > 0 && removedSection}
    </>
  );
}
