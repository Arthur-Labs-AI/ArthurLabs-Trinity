import type { ConnectionTest, ListenState, TestReason } from "@arthur/contracts";
import { groupFingerprint } from "./fingerprint";
import { usePairedDevices } from "./use-paired-devices";

export const PAIRED_HEADING = "Paired devices";
export const PAIRED_INTRO = "Compare the key fingerprints: the same device shows the same fingerprint on both screens.";
export const PAIRED_THIS_DEVICE = "This device";
export const PAIRED_UNKNOWN_NAME = "Paired device";
export const PAIRED_LISTENING: Record<ListenState, string> = {
  on: "Listening for your paired devices while this app is open and sync is on.",
  off: "Not listening for other devices right now.",
  unavailable: "This device could not start listening, so other devices cannot reach it. Another program may be using the port.",
};
export const TEST_FAILED: Record<TestReason, string> = {
  sync_off: "Turn on sync first.",
  no_address: "This device does not know where the other one is yet. Open Arthur on the other device so it connects here once, or pair again.",
  unreachable: "Nothing answered. Check that both devices are on the same Wi-Fi network and that Arthur is open on the other one.",
  not_trusted: "Something answered, but it is not that paired device. Nothing was shared.",
  timeout: "It connected but did not answer in time. Try again.",
  not_paired: "That device is not paired with this one.",
  other: "The test did not work. Try again.",
};

export const describeTest = (test: ConnectionTest): string =>
  test.result === "ok" ? `Connected in ${test.millis ?? 0} ms. It is the paired device.` : TEST_FAILED[test.reason ?? "other"];

/** The paired devices with their key fingerprints, and a Test connection button for each other device. */
export function PairedDevices({ refreshKey }: { refreshKey: number }) {
  const { view, results, testing, problem, test } = usePairedDevices(refreshKey);
  if (view === null && problem === null) return null;
  return (
    <section aria-labelledby="paired-devices-heading" className="add-device">
      <h4 id="paired-devices-heading">{PAIRED_HEADING}</h4>
      {view !== null && view.devices.length > 0 && <p className="note">{PAIRED_INTRO}</p>}
      {view !== null && <p className="note">{PAIRED_LISTENING[view.listening]}</p>}
      {view !== null && view.devices.length > 0 && (
        <ul className="paired-list">
          {view.devices.map((device) => {
            const result = results[device.fingerprint];
            return (
              <li key={device.fingerprint}>
                <dl className="kv">
                  <dt>Name</dt>
                  <dd>{device.thisDevice ? PAIRED_THIS_DEVICE : (device.name ?? PAIRED_UNKNOWN_NAME)}</dd>
                  <dt>Key fingerprint</dt>
                  <dd>{groupFingerprint(device.fingerprint)}</dd>
                  {device.address !== undefined && (
                    <>
                      <dt>Last seen at</dt>
                      <dd>{device.address}</dd>
                    </>
                  )}
                </dl>
                {!device.thisDevice && (
                  <p>
                    <button type="button" disabled={testing !== null} onClick={() => void test(device.fingerprint)}>
                      {testing === device.fingerprint ? "Testing…" : "Test connection"}
                    </button>
                  </p>
                )}
                {result !== undefined && (
                  <p role="status" className={result.result === "ok" ? undefined : "alert"}>
                    {describeTest(result)}
                  </p>
                )}
              </li>
            );
          })}
        </ul>
      )}
      {problem !== null && (
        <p role="alert" className="alert">
          {problem}
        </p>
      )}
    </section>
  );
}
