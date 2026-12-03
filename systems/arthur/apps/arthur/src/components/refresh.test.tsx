import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { SyncStatus } from "@arthur/contracts";
import { createPreviewClient } from "../client/preview-client";
import { NOTHING, renderApp, renderMobile } from "../test/render";
import { usePhoneViewport } from "../test/viewport";
import { REFRESH_LABEL } from "./RefreshButton";

const phone = usePhoneViewport(390);
const paired = { enabled: true, journal: "active", pairing: "available", pairedDevices: 1, lastSyncAt: null } satisfies SyncStatus;
const LATE = "Arrived from the other device";

describe("Refresh", () => {
  it("shows a capture that arrived behind the screen's back, on the desktop", async () => {
    const client = createPreviewClient({ distillation: NOTHING });
    renderApp(client, "home");
    await screen.findByText("Nothing captured yet");
    // Another device synced it in: nothing on this screen did it.
    await client.createCapture({ source: "text", content: LATE });
    expect(screen.queryByText(LATE)).toBeNull();
    fireEvent.click(within(screen.getByRole("navigation", { name: "Secondary" })).getByRole("button", { name: REFRESH_LABEL }));
    expect(await screen.findByText(LATE)).toBeTruthy();
  });

  it("shows it on the phone too", async () => {
    phone.start();
    const client = createPreviewClient({ distillation: NOTHING });
    renderMobile(client, "home");
    await screen.findByRole("button", { name: "Settings" });
    await client.createCapture({ source: "text", content: LATE });
    expect(screen.queryByText(LATE)).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: REFRESH_LABEL }));
    expect(await screen.findByText(LATE)).toBeTruthy();
  });

  it("starts no sync and no pairing: it only reads this device again", async () => {
    const client = createPreviewClient({ distillation: NOTHING, syncStatus: paired });
    const start = vi.spyOn(client, "startSync");
    const status = vi.spyOn(client, "getSyncStatus");
    renderApp(client, "home");
    await screen.findByText("Nothing captured yet");
    fireEvent.click(within(screen.getByRole("navigation", { name: "Secondary" })).getByRole("button", { name: REFRESH_LABEL }));
    await waitFor(() => expect(screen.getByRole("button", { name: REFRESH_LABEL })).toBeTruthy());
    expect(start).not.toHaveBeenCalled();
    expect(status.mock.calls.length).toBeLessThanOrEqual(1);
  });

  it("reads the screens again by itself when a sync has just finished", async () => {
    const client = createPreviewClient({ distillation: NOTHING, syncStatus: paired });
    const reads = vi.spyOn(client, "listCaptures");
    renderApp(client, "settings");
    const list = (await screen.findByRole("heading", { name: "Paired devices" })).closest("section") as HTMLElement;
    const before = reads.mock.calls.length;
    fireEvent.click(await within(list).findByRole("button", { name: "Sync now" }));
    await within(list).findByText(/^Done\./, {}, { timeout: 4000 });
    await waitFor(() => expect(reads.mock.calls.length).toBeGreaterThan(before));
  });
});
