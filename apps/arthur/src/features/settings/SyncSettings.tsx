import type { SyncRecoveryReason, SyncStatus } from "@arthur/contracts";
import { useSyncStatus } from "./use-sync-status";

/**
 * Using Arthur across devices is not available yet, and this section says so (and never words it as if sync worked: a test guards that). What it can truthfully add is whether Arthur
 * is keeping its private change record on this device, and, if that stopped, that capture and editing are unaffected.
 */
export const SYNC_UNAVAILABLE = "Using Arthur on more than one device is not available yet.";
export const SYNC_RECORD_ON = "Arthur is already keeping a private record of your changes on this device, so it will be ready when that feature arrives.";
export const SYNC_RECORD_STOPPED = "Arthur stopped keeping its change record on this device. Your captures, recall and editing are not affected.";
export const SYNC_REASONS: Record<SyncRecoveryReason, string | null> = {
  start_failed: "It could not start when Arthur opened.",
  write_refused: "It could not record one of your changes.",
  unknown: null,
};

/** A calendar date is enough, and it keeps the text identical wherever the app runs. */
const day = (rfc3339: string): string => (Number.isNaN(Date.parse(rfc3339)) ? rfc3339 : new Date(rfc3339).toISOString().slice(0, 10));

function Detail({ sync, variant }: { sync: SyncStatus; variant: "desktop" | "mobile" }) {
  const reason = sync.recoveryReason ? SYNC_REASONS[sync.recoveryReason] : null;
  return (
    <>
      {sync.journal === "recovery" ? (
        <p className={variant === "mobile" ? "m-note-block" : "note"}>
          {SYNC_RECORD_STOPPED} {reason} {sync.recoveredAt ? `Stopped on ${day(sync.recoveredAt)}.` : null}
        </p>
      ) : (
        <p className={variant === "mobile" ? undefined : "note"}>
          {SYNC_UNAVAILABLE} {sync.journal === "active" ? SYNC_RECORD_ON : null}
        </p>
      )}
      <dl className={variant === "mobile" ? "m-kv" : "kv"}>
        <dt>Other devices</dt>
        <dd>{sync.pairedDevices === 0 ? "None paired" : `${sync.pairedDevices} paired`}</dd>
        <dt>Last sync</dt>
        <dd>{sync.lastSyncAt === null ? "Never" : day(sync.lastSyncAt)}</dd>
      </dl>
    </>
  );
}

export function SyncSettings({ variant }: { variant: "desktop" | "mobile" }) {
  const state = useSyncStatus();
  if (state.status === "loading") return <p role="status">Checking sync status…</p>;
  if (state.status === "error") {
    return (
      <p role="alert" className={variant === "mobile" ? "m-note-block err" : "alert"}>
        Could not read the sync status: {state.message}
      </p>
    );
  }
  return <Detail sync={state.sync} variant={variant} />;
}
