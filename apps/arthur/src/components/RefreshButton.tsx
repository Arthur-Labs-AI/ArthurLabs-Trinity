import { useState } from "react";
import { useProjects } from "../features/projects/projects-context";
import { Icon } from "./icons";
import { msg, translate } from "../i18n";

export const REFRESH_LABEL = msg("Refresh");

/**
 * Reads everything again from this device's own storage, so items that arrived from another device (or changed behind
 * this screen) show up without relaunching the app. It starts no network activity.
 */
export function RefreshButton({ variant }: { variant: "rail" | "mobile" }) {
  const { reloadAll } = useProjects();
  const [busy, setBusy] = useState(false);
  const run = () => {
    setBusy(true);
    void reloadAll().finally(() => setBusy(false));
  };
  if (variant === "mobile") {
    return (
      <button type="button" className="m-iconbtn" aria-label={translate(REFRESH_LABEL)} disabled={busy} onClick={run}>
        <Icon name="refresh" />
      </button>
    );
  }
  return (
    <button type="button" disabled={busy} onClick={run}>
      <Icon name="refresh" />
      {translate(REFRESH_LABEL)}
    </button>
  );
}
