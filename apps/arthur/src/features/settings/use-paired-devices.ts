import { useCallback, useEffect, useState } from "react";
import type { ConnectionTest, PairedDevicesView } from "@arthur/contracts";
import { useArthurClient } from "../../hooks/use-arthur-client";

export interface PairedDevicesControl {
  /** `null` until the first answer (or if it could not be read). */
  view: PairedDevicesView | null;
  /** Test results by fingerprint; a missing entry has not been tested (or is being tested, see `testing`). */
  results: Record<string, ConnectionTest | undefined>;
  /** The fingerprint being tested right now, if any. */
  testing: string | null;
  problem: string | null;
  test(fingerprint: string): Promise<void>;
  /** Saves an address typed by hand; resolves with the words to show when it was refused, else `null`. */
  saveAddress(fingerprint: string, address: string): Promise<string | null>;
}

/**
 * The paired devices. It reads the list when the screen opens and whenever `refreshKey` changes (for example when the
 * count of paired devices does); a test runs only when a person asks for it.
 */
export function usePairedDevices(refreshKey: number): PairedDevicesControl {
  const client = useArthurClient();
  const [view, setView] = useState<PairedDevicesView | null>(null);
  const [results, setResults] = useState<Record<string, ConnectionTest | undefined>>({});
  const [testing, setTesting] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    client.listPairedDevices().then(
      (next) => {
        if (!cancelled) setView(next);
      },
      (error: unknown) => {
        if (!cancelled) setProblem(error instanceof Error ? error.message : String(error));
      },
    );
    return () => {
      cancelled = true;
    };
  }, [client, refreshKey]);

  const test = useCallback(
    async (fingerprint: string) => {
      setTesting(fingerprint);
      setProblem(null);
      setResults((previous) => ({ ...previous, [fingerprint]: undefined }));
      try {
        const answer = await client.testConnection(fingerprint);
        setResults((previous) => ({ ...previous, [fingerprint]: answer }));
        // A device that answered has just been seen: its address may be new.
        client.listPairedDevices().then(setView, () => undefined);
      } catch (error: unknown) {
        setProblem(error instanceof Error ? error.message : String(error));
      } finally {
        setTesting(null);
      }
    },
    [client],
  );

  const saveAddress = useCallback(
    async (fingerprint: string, address: string): Promise<string | null> => {
      try {
        const answer = await client.setPeerAddress(fingerprint, address);
        if (!answer.saved) return answer.reason === "not_paired" ? "That device is not paired with this one." : "That is not a private network address such as 192.168.1.20.";
        // The next test uses it; forget the old result, which was about the old address.
        setResults((previous) => ({ ...previous, [fingerprint]: undefined }));
        client.listPairedDevices().then(setView, () => undefined);
        return null;
      } catch (error: unknown) {
        return error instanceof Error ? error.message : String(error);
      }
    },
    [client],
  );

  return { view, results, testing, problem, test, saveAddress };
}
