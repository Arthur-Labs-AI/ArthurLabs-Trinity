import { useState } from "react";
import { useProjects } from "../projects/projects-context";
import type { SyncRecoveryReason, SyncStatus } from "@arthur/contracts";
import { useSyncStatus, type SyncControl } from "./use-sync-status";
import { AddDevice } from "./AddDevice";
import { JoinDevice } from "./JoinDevice";
import { PairedDevices } from "./PairedDevices";
import { useT, translate, msg, lazyMessages } from "../../i18n";

export const SYNC_UNAVAILABLE = msg("Using Arthur on more than one device is not available yet.");
export const SYNC_RECORD_STOPPED = msg("Arthur stopped keeping its change record on this device. Your captures, recall and editing are not affected.");
export const SYNC_SWITCH_LABEL = msg("Prepare this device for sync");
export const SYNC_SWITCH_BLOCKED = msg("It cannot be turned on while Arthur is not keeping its change record.");
export const DESKTOP_SYNC_OFF = msg("Turn on sync to add your phone. New items move when you choose Sync now.");
export const SYNC_REASONS: Record<SyncRecoveryReason, string | null> = lazyMessages({
  start_failed: msg("It could not start when Arthur opened."),
  write_refused: msg("It could not record one of your changes."),
  unknown: null,
});

/** A calendar date is enough, and it keeps the text identical wherever the app runs. */
const day = (rfc3339: string): string => (Number.isNaN(Date.parse(rfc3339)) ? rfc3339 : new Date(rfc3339).toISOString().slice(0, 10));

function Detail({ sync, variant, control }: { sync: SyncStatus; variant: "desktop" | "mobile"; control: SyncControl }) {
  const t = useT();
  const mobile = variant === "mobile";
  const [joinedHere, setJoinedHere] = useState(false);
  const { reloadAll } = useProjects();
  const reason = sync.recoveryReason ? SYNC_REASONS[sync.recoveryReason] : null;
  const blocked = !sync.enabled && sync.journal !== "active";
  const ready = sync.enabled && sync.pairing === "available";
  return (
    <div className={mobile ? undefined : "sync-panel"}>
      <div className={mobile ? undefined : "sync-preference"}>
        <label className="sr-toggle">
          <input type="checkbox" role="switch" checked={sync.enabled} disabled={control.saving || blocked} onChange={(event) => void control.setEnabled(event.target.checked)} />
          <span>{translate(SYNC_SWITCH_LABEL)}</span>
          <b className="sr-onoff">{sync.enabled ? t("On") : t("Off")}</b>
        </label>
        {sync.journal === "recovery" ? (
          <p className={mobile ? "m-note-block" : "note"}>
            {translate(SYNC_RECORD_STOPPED)} {reason} {sync.recoveredAt ? translate("Stopped on {p0}.", { p0: day(sync.recoveredAt) }) : null}
            {blocked ? ` ${translate(SYNC_SWITCH_BLOCKED)}` : null}
          </p>
        ) : blocked || (sync.enabled && !ready) ? (
          <p className={mobile ? undefined : "note"}>{translate(SYNC_UNAVAILABLE)}</p>
        ) : !sync.enabled ? (
          <p className={mobile ? undefined : "note"}>
            {mobile ? t("Turn on sync to pair this phone with your computer.") : translate(DESKTOP_SYNC_OFF)}
          </p>
        ) : null}
        {control.problem && <p role="alert" className={mobile ? "m-note-block err" : "alert"}>{control.problem}</p>}
      </div>
      {!mobile && ready && <AddDevice onPaired={control.refresh} hasPeers={sync.pairedDevices > 0} />}
      {mobile && ready && (sync.pairedDevices === 0 || joinedHere) && (
        <JoinDevice onPaired={() => { setJoinedHere(true); control.refresh(); }} />
      )}
      {ready && (
        <>
          <PairedDevices
            onRemoved={control.refresh}
            onReconnected={control.refresh}
            variant={variant}
            refreshKey={sync.pairedDevices}
            onSynced={() => {
              control.refresh();
              void reloadAll();
            }}
          />
          {sync.pairedDevices > 0 && (
            <dl className={mobile ? "m-kv" : "sync-last"}>
              <dt>{t("Last sync")}</dt>
              <dd>{sync.lastSyncAt === null ? t("Never") : day(sync.lastSyncAt)}</dd>
            </dl>
          )}
        </>
      )}
    </div>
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
