import { useState } from "react";
import { useProjects } from "../projects/projects-context";
import type { SyncRecoveryReason, SyncStatus } from "@arthur/contracts";
import { useSyncStatus, type SyncControl } from "./use-sync-status";
import { AddDevice } from "./AddDevice";
import { JoinDevice } from "./JoinDevice";
import { PairedDevices } from "./PairedDevices";
import { useT, translate, msg, lazyMessages } from "../../i18n";

/**
 * Using Arthur across devices is not available yet, and this section says so (and never words it as if sync worked: a test guards that). What it can truthfully add is whether Arthur
 * is keeping its private change record on this device, and, if that stopped, that capture and editing are unaffected.
 */
export const SYNC_UNAVAILABLE = msg("Using Arthur on more than one device is not available yet.");
export const SYNC_RECORD_ON = msg("Arthur is already keeping a private record of your changes on this device, so it will be ready when that feature arrives.");
export const SYNC_RECORD_STOPPED = msg("Arthur stopped keeping its change record on this device. Your captures, recall and editing are not affected.");
export const SYNC_SWITCH_LABEL = msg("Prepare this device for sync");
export const SYNC_SWITCH_NOTE = msg("Off by default. When you turn it on, this device is ready to be paired with another one. Pairing is not available yet, so nothing is shared.");
export const SYNC_ON_NOTE = msg("On. No other device is paired, and pairing is not available yet, so nothing is shared.");
export const SYNC_ON_NOTE_PAIRING = msg("On. You can add another device below. Nothing is shared between devices yet.");
export const SYNC_ON_NOTE_JOIN = msg("On. You can join another device below. Nothing is shared between devices yet.");
export const SYNC_MANUAL = msg("Sync is manual for now: open Arthur on both paired devices on the same Wi-Fi and press Sync now. Nothing syncs by itself.");
export const SYNC_ON_NOTE_MANUAL = msg("On. Nothing is shared until you press Sync now on a paired device below.");
export const SYNC_SWITCH_BLOCKED = msg("It cannot be turned on while Arthur is not keeping its change record.");
export const SYNC_REASONS: Record<SyncRecoveryReason, string | null> = lazyMessages({
  start_failed: msg("It could not start when Arthur opened."),
  write_refused: msg("It could not record one of your changes."),
  unknown: null,
});

/** A calendar date is enough, and it keeps the text identical wherever the app runs. */
const day = (rfc3339: string): string => (Number.isNaN(Date.parse(rfc3339)) ? rfc3339 : new Date(rfc3339).toISOString().slice(0, 10));

function Detail({ sync, variant, control }: { sync: SyncStatus; variant: "desktop" | "mobile"; control: SyncControl }) {
  const t = useT();
  const [joinedHere, setJoinedHere] = useState(false);
  const { reloadAll } = useProjects();
  const reason = sync.recoveryReason ? SYNC_REASONS[sync.recoveryReason] : null;
  const blocked = !sync.enabled && sync.journal !== "active";
  return (
    <>
      {sync.journal === "recovery" ? (
        <p className={variant === "mobile" ? "m-note-block" : "note"}>
          {translate(SYNC_RECORD_STOPPED)} {reason} {sync.recoveredAt ? translate("Stopped on {p0}.", { p0: day(sync.recoveredAt) }) : null}
        </p>
      ) : (
        <p className={variant === "mobile" ? undefined : "note"}>
          {sync.pairing === "available" && sync.pairedDevices > 0 ? translate(SYNC_MANUAL) : translate(SYNC_UNAVAILABLE)} {sync.journal === "active" ? translate(SYNC_RECORD_ON) : null}
        </p>
      )}
      <label className="sr-toggle">
        <input type="checkbox" role="switch" checked={sync.enabled} disabled={control.saving || blocked} onChange={(event) => void control.setEnabled(event.target.checked)} />
        <span>{translate(SYNC_SWITCH_LABEL)}</span>
        <b className="sr-onoff">{sync.enabled ? "On" : translate("Off")}</b>
      </label>
      <p role="note" className={variant === "mobile" ? undefined : "note"}>
        {sync.enabled
          ? sync.pairing === "available"
            ? sync.pairedDevices > 0
              ? translate(SYNC_ON_NOTE_MANUAL)
              : variant === "mobile"
                ? translate(SYNC_ON_NOTE_JOIN)
                : translate(SYNC_ON_NOTE_PAIRING)
            : translate(SYNC_ON_NOTE)
          : translate(SYNC_SWITCH_NOTE)} {blocked && sync.journal === "recovery" ? translate(SYNC_SWITCH_BLOCKED) : null}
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
        <dt>{t("Other devices")}</dt>
        <dd>{sync.pairedDevices === 0 ? translate("None paired") : translate("{pairedDevices} paired", { pairedDevices: sync.pairedDevices })}</dd>
        <dt>{t("Last sync")}</dt>
        <dd>{sync.lastSyncAt === null ? translate("Never") : day(sync.lastSyncAt)}</dd>
      </dl>
    </>
  );
}

export function SyncSettings({ variant }: { variant: "desktop" | "mobile" }) {
  const t = useT();
  const control = useSyncStatus();
  const { state } = control;
  if (state.status === "loading") return <p role="status">{t("Checking sync status…")}</p>;
  if (state.status === "error") {
    return (
      <p role="alert" className={variant === "mobile" ? "m-note-block err" : "alert"}>
        {t("Could not read the sync status:")} {state.message}
      </p>
    );
  }
  return <Detail sync={state.sync} variant={variant} control={control} />;
}
