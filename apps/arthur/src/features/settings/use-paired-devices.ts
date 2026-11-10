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

  return { view, results, testing, problem, test };
}
