import { useEffect, useState } from "react";
import type { SyncStatus } from "@arthur/contracts";
import { useArthurClient } from "../../hooks/use-arthur-client";

export type SyncStatusState =
  | { status: "loading" }
  | { status: "ready"; sync: SyncStatus }
  | { status: "error"; message: string };

/** Read once when the screen opens; nothing here starts a sync or touches the network. */
export function useSyncStatus(): SyncStatusState {
  const client = useArthurClient();
  const [state, setState] = useState<SyncStatusState>({ status: "loading" });

  useEffect(() => {
    let cancelled = false;
    setState({ status: "loading" });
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
  }, [client]);

  return state;
}
