import { fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { SyncStatus } from "@arthur/contracts";
import { createPreviewClient } from "../../client/preview-client";
import { NOTHING, renderApp, renderMobile } from "../../test/render";
import { usePhoneViewport } from "../../test/viewport";
import { SYNC_RECORD_ON, SYNC_RECORD_STOPPED, SYNC_REASONS, SYNC_UNAVAILABLE } from "./SyncSettings";

const phone = usePhoneViewport(390);
const base = { pairing: "unavailable", pairedDevices: 0, lastSyncAt: null } as const;
const states = {
  off: { ...base, journal: "off" },
  active: { ...base, journal: "active" },
  startFailed: { ...base, journal: "recovery", recoveryReason: "start_failed", recoveredAt: "2026-11-09T09:30:00Z" },
  writeRefused: { ...base, journal: "recovery", recoveryReason: "write_refused", recoveredAt: "2026-11-09T09:30:00Z" },
  unknown: { ...base, journal: "recovery", recoveryReason: "unknown" },
} satisfies Record<string, SyncStatus>;
const client = (syncStatus: SyncStatus) => createPreviewClient({ distillation: NOTHING, syncStatus });
const sync = () => screen.findByRole("heading", { name: "Sync" }).then((h) => h.closest("section") as HTMLElement);

describe("Sync section of Settings (desktop)", () => {
  it("says plainly that syncing is not available, and promises nothing more when there is no change record", async () => {
    renderApp(client(states.off), "settings");
    const section = await sync();
    await within(section).findByText(new RegExp(SYNC_UNAVAILABLE));
    expect(within(section).queryByText(new RegExp(SYNC_RECORD_ON))).toBeNull();
    expect(within(section).getByText("None paired")).toBeTruthy();
    expect(within(section).getByText("Never")).toBeTruthy();
  });

  it("says the private change record is being kept when it is", async () => {
    renderApp(client(states.active), "settings");
    const section = await sync();
    await within(section).findByText(new RegExp(SYNC_RECORD_ON));
    expect(within(section).getByText(new RegExp(SYNC_UNAVAILABLE))).toBeTruthy();
  });

  it.each([
    ["startFailed", SYNC_REASONS.start_failed, true],
    ["writeRefused", SYNC_REASONS.write_refused, true],
    ["unknown", null, false],
  ] as const)("explains a stopped change record (%s) without technical detail and says nothing else is affected", async (name, reason, dated) => {
    renderApp(client(states[name]), "settings");
    const section = await sync();
    const note = await within(section).findByText(new RegExp(SYNC_RECORD_STOPPED));
    if (reason) expect(note.textContent).toContain(reason);
    expect(note.textContent?.includes("Stopped on 2026-11-09.")).toBe(dated);
    expect(note.textContent).not.toMatch(/journal|observer|trigger|sqlite|rejected|recovery/i);
    expect(within(section).queryByText(new RegExp(SYNC_RECORD_ON))).toBeNull();
  });

  it("shows an error instead of guessing when the status cannot be read", async () => {
    const c = client(states.active);
    c.getSyncStatus = () => Promise.reject(new Error("ipc down"));
    renderApp(c, "settings");
    const section = await sync();
    expect((await within(section).findByRole("alert")).textContent).toContain("ipc down");
  });

  it("offers no control: nothing in the section can start, pair or change anything", async () => {
    renderApp(client(states.active), "settings");
    const section = await sync();
    await within(section).findByText(new RegExp(SYNC_RECORD_ON));
    expect(within(section).queryAllByRole("button")).toHaveLength(0);
    expect(within(section).queryAllByRole("switch")).toHaveLength(0);
  });
});

describe("Sync section of Settings (phone)", () => {
  it("shows the same truthful status on the phone", async () => {
    phone.start();
    renderMobile(client(states.startFailed), "home");
    fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
    const section = (await screen.findByRole("heading", { name: "Sync" })).closest("section") as HTMLElement;
    expect((await within(section).findByText(new RegExp(SYNC_RECORD_STOPPED))).textContent).toContain(SYNC_REASONS.start_failed);
    expect(within(section).getByText("None paired")).toBeTruthy();
  });
});
