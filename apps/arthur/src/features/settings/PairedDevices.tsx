import { useState } from "react";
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
  no_address: "This device does not know where the other one is yet. Type its address below (it shows its own address under This device), or test from the other device first.",
  unreachable: "Nothing answered. Check that both devices are on the same Wi-Fi network, that Arthur is open on the other one and that its address below is right.",
  not_trusted: "Something answered, but it is not that paired device. Nothing was shared.",
  timeout: "It connected but did not answer in time. Try again.",
  not_paired: "That device is not paired with this one.",
  other: "The test did not work. Try again.",
};
export const ADDRESS_HELP = "On the other device, its own address is shown under This device. Type it here only if the test cannot find it.";

export const describeTest = (test: ConnectionTest): string =>
  test.result === "ok" ? `Connected in ${test.millis ?? 0} ms. It is the paired device.` : TEST_FAILED[test.reason ?? "other"];

/** Typing in where another device is, for when it cannot be found by itself. */
function AddressEditor({ current, onSave }: { current: string | undefined; onSave: (address: string) => Promise<string | null> }) {
  const [text, setText] = useState(current ?? "");
  const [problem, setProblem] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);
  return (
    <details>
      <summary>Set its address by hand</summary>
      <p className="note">{ADDRESS_HELP}</p>
      <label>
        Address of the other device
        <input
          type="text"
          inputMode="decimal"
          aria-label="Address of the other device"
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
          Save address
        </button>
      </p>
      {saved && <p role="status">Saved. Press Test connection to try it.</p>}
      {problem !== null && (
        <p role="alert" className="alert">
          {problem}
        </p>
      )}
    </details>
  );
}

/** The paired devices with their key fingerprints, and a Test connection button for each other device. */
export function PairedDevices({ refreshKey }: { refreshKey: number }) {
  const { view, results, testing, problem, test, saveAddress } = usePairedDevices(refreshKey);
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
                      <dt>{device.thisDevice ? "Address" : "Last seen at"}</dt>
                      <dd>{device.address}</dd>
                    </>
                  )}
                </dl>
                {!device.thisDevice && (
                  <>
                    <p>
                      <button type="button" className="btn" disabled={testing !== null} onClick={() => void test(device.fingerprint)}>
                        {testing === device.fingerprint ? "Testing…" : "Test connection"}
                      </button>
                    </p>
                    {result !== undefined && (
                      <p role="status" className={result.result === "ok" ? undefined : "alert"}>
                        {describeTest(result)}
                      </p>
                    )}
                    <AddressEditor current={device.address} onSave={(address) => saveAddress(device.fingerprint, address)} />
                  </>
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
