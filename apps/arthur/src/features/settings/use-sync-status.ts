import { useEffect, useState } from "react";
import type { SyncStatus } from "@arthur/contracts";
import { useArthurClient } from "../../hooks/use-arthur-client";

export type SyncStatusState =
  | { status: "loading" }
  | { status: "ready"; sync: SyncStatus }
  | { status: "error"; message: string };

export interface SyncControl {
  state: SyncStatusState;
  /** True while a change to the switch is being saved. */
  saving: boolean;
  /** Why the last change failed (safe to show); cleared by the next attempt. */
  problem: string | null;
  setEnabled(enabled: boolean): Promise<void>;
  /** Reads the status again (for example after a device was added). */
  refresh(): void;
}

/** Read once when the screen opens; nothing here starts a sync or touches the network. */
export function useSyncStatus(): SyncControl {
  const client = useArthurClient();
  const [state, setState] = useState<SyncStatusState>({ status: "loading" });
  const [saving, setSaving] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);

  const setEnabled = async (enabled: boolean) => {
    setSaving(true);
    setProblem(null);
    try {
      const sync = await client.setSyncEnabled(enabled);
      setState({ status: "ready", sync });
    } catch (error: unknown) {
      setProblem(error instanceof Error ? error.message : String(error));
    } finally {
      setSaving(false);
    }
  };

  const [reads, setReads] = useState(0);
  useEffect(() => {
    let cancelled = false;
    if (reads === 0) setState({ status: "loading" });
    client.getSyncStatus().then(
      (sync) => {
        if (!cancelled) setState({ status: "ready", sync });
      },
      (error: unknown) => {
        if (!cancelled) setState({ status: "error", message: error instanceof Error ? error.message : String(error) });
      },
    );
    return () => {
      cancelled = true;
    };
  }, [client, reads]);

  return { state, saving, problem, setEnabled, refresh: () => setReads((n) => n + 1) };
}
