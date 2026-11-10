import { useState } from "react";
import { useProjects } from "../projects/projects-context";
import type { SyncRecoveryReason, SyncStatus } from "@arthur/contracts";
import { useSyncStatus, type SyncControl } from "./use-sync-status";
import { AddDevice } from "./AddDevice";
import { JoinDevice } from "./JoinDevice";
import { PairedDevices } from "./PairedDevices";

/**
 * Using Arthur across devices is not available yet, and this section says so (and never words it as if sync worked: a test guards that). What it can truthfully add is whether Arthur
 * is keeping its private change record on this device, and, if that stopped, that capture and editing are unaffected.
 */
export const SYNC_UNAVAILABLE = "Using Arthur on more than one device is not available yet.";
export const SYNC_RECORD_ON = "Arthur is already keeping a private record of your changes on this device, so it will be ready when that feature arrives.";
export const SYNC_RECORD_STOPPED = "Arthur stopped keeping its change record on this device. Your captures, recall and editing are not affected.";
export const SYNC_SWITCH_LABEL = "Prepare this device for sync";
export const SYNC_SWITCH_NOTE = "Off by default. When you turn it on, this device is ready to be paired with another one. Pairing is not available yet, so nothing is shared.";
export const SYNC_ON_NOTE = "On. No other device is paired, and pairing is not available yet, so nothing is shared.";
export const SYNC_ON_NOTE_PAIRING = "On. You can add another device below. Nothing is shared between devices yet.";
export const SYNC_ON_NOTE_JOIN = "On. You can join another device below. Nothing is shared between devices yet.";
export const SYNC_MANUAL = "Sync is manual for now: open Arthur on both paired devices on the same Wi-Fi and press Sync now. Nothing syncs by itself.";
export const SYNC_ON_NOTE_MANUAL = "On. Nothing is shared until you press Sync now on a paired device below.";
export const SYNC_SWITCH_BLOCKED = "It cannot be turned on while Arthur is not keeping its change record.";
export const SYNC_REASONS: Record<SyncRecoveryReason, string | null> = {
  start_failed: "It could not start when Arthur opened.",
  write_refused: "It could not record one of your changes.",
  unknown: null,
};

/** A calendar date is enough, and it keeps the text identical wherever the app runs. */
const day = (rfc3339: string): string => (Number.isNaN(Date.parse(rfc3339)) ? rfc3339 : new Date(rfc3339).toISOString().slice(0, 10));

function Detail({ sync, variant, control }: { sync: SyncStatus; variant: "desktop" | "mobile"; control: SyncControl }) {
  const [joinedHere, setJoinedHere] = useState(false);
  const { reloadAll } = useProjects();
  const reason = sync.recoveryReason ? SYNC_REASONS[sync.recoveryReason] : null;
  const blocked = !sync.enabled && sync.journal !== "active";
  return (
    <>
      {sync.journal === "recovery" ? (
        <p className={variant === "mobile" ? "m-note-block" : "note"}>
          {SYNC_RECORD_STOPPED} {reason} {sync.recoveredAt ? `Stopped on ${day(sync.recoveredAt)}.` : null}
        </p>
      ) : (
        <p className={variant === "mobile" ? undefined : "note"}>
          {sync.pairing === "available" && sync.pairedDevices > 0 ? SYNC_MANUAL : SYNC_UNAVAILABLE} {sync.journal === "active" ? SYNC_RECORD_ON : null}
        </p>
      )}
      <label className="sr-toggle">
        <input type="checkbox" role="switch" checked={sync.enabled} disabled={control.saving || blocked} onChange={(event) => void control.setEnabled(event.target.checked)} />
        <span>{SYNC_SWITCH_LABEL}</span>
        <b className="sr-onoff">{sync.enabled ? "On" : "Off"}</b>
      </label>
      <p role="note" className={variant === "mobile" ? undefined : "note"}>
        {sync.enabled
          ? sync.pairing === "available"
            ? sync.pairedDevices > 0
              ? SYNC_ON_NOTE_MANUAL
              : variant === "mobile"
                ? SYNC_ON_NOTE_JOIN
                : SYNC_ON_NOTE_PAIRING
            : SYNC_ON_NOTE
          : SYNC_SWITCH_NOTE} {blocked && sync.journal === "recovery" ? SYNC_SWITCH_BLOCKED : null}
      </p>
      {control.problem && (
        <p role="alert" className={variant === "mobile" ? "m-note-block err" : "alert"}>
          {control.problem}
        </p>
      )}
      {variant === "desktop" && sync.pairing === "available" && <AddDevice onPaired={control.refresh} />}
      {variant === "mobile" && sync.pairing === "available" && (sync.pairedDevices === 0 || joinedHere) && (
        <JoinDevice
          onPaired={() => {
            // Keep the section (and its "joined" message) after the count goes up.
            setJoinedHere(true);
            control.refresh();
          }}
        />
      )}
      {sync.pairing === "available" && sync.pairedDevices > 0 && <PairedDevices
          refreshKey={sync.pairedDevices}
          onSynced={() => {
            // Items that just arrived must show without relaunching the app.
            control.refresh();
            void reloadAll();
          }}
        />}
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
  const control = useSyncStatus();
  const { state } = control;
  if (state.status === "loading") return <p role="status">Checking sync status…</p>;
  if (state.status === "error") {
    return (
      <p role="alert" className={variant === "mobile" ? "m-note-block err" : "alert"}>
        Could not read the sync status: {state.message}
      </p>
    );
  }
  return <Detail sync={state.sync} variant={variant} control={control} />;
}
