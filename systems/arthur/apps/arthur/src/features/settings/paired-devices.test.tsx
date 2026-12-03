import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { SyncStatus } from "@arthur/contracts";
import { createPreviewClient, type PreviewLinkOptions, type PreviewSyncOptions } from "../../client/preview-client";
import { NOTHING, renderApp, renderMobile } from "../../test/render";
import { usePhoneViewport } from "../../test/viewport";
import { groupFingerprint } from "./fingerprint";
import { PAIRED_LISTENING, PAIRED_THIS_DEVICE, PAIRED_UNKNOWN_NAME, RECEIVED_FULL, RECEIVED_NEAR, SYNC_ATTENTION, SYNC_RUN_FAILED, SYNC_RUNNING, SYNC_SCOPE, TEST_FAILED, receivedLine } from "./PairedDevices";

const phone = usePhoneViewport(390);
const paired = { enabled: true, journal: "active", pairing: "available", pairedDevices: 1, lastSyncAt: null } satisfies SyncStatus;
const client = (syncStatus: SyncStatus, link?: PreviewLinkOptions, sync?: PreviewSyncOptions) => createPreviewClient({ distillation: NOTHING, syncStatus, link, sync });
const section = () => screen.findByRole("heading", { name: "Paired devices" }).then((h) => h.closest("section") as HTMLElement);

function openDetails(scope: HTMLElement, name: string) {
  const details = within(scope).getByText(name).closest("details")!;
  expect(details.open).toBe(false);
  details.open = true;
  return details;
}

describe("fingerprints", () => {
  it("are grouped in fours whatever spelling they arrive in", () => {
    expect(groupFingerprint("ab12cd34ef567890")).toBe("AB12 CD34 EF56 7890");
    expect(groupFingerprint("ab12 cd34 ef56 7890")).toBe("AB12 CD34 EF56 7890");
    expect(groupFingerprint("  AB12CD34EF56  ")).toBe("AB12 CD34 EF56");
  });
});

describe("Paired devices (desktop Settings)", () => {
  it("is absent while no device is paired", async () => {
    renderApp(client({ ...paired, pairedDevices: 0 }), "settings");
    await screen.findByRole("heading", { name: "Sync" });
    expect(screen.queryByRole("heading", { name: "Paired devices" })).toBeNull();
  });

  it("offers no Sync now, no test and no list while sync is off, even with a device paired", async () => {
    renderApp(client({ ...paired, enabled: false, pairing: "unavailable" }), "settings");
    await screen.findByRole("heading", { name: "Sync" });
    expect(screen.queryByRole("heading", { name: "Paired devices" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Sync now" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Test connection" })).toBeNull();
  });

  it("shows the peer and primary sync action, and keeps technical details collapsed", async () => {
    renderApp(client(paired), "settings");
    const list = await section();
    const peer = await within(list).findByRole("listitem");
    expect(within(peer).getByText("Pixel phone")).toBeTruthy();
    expect(within(peer).getByRole("button", { name: "Sync now" })).toBeTruthy();
    const connection = openDetails(peer, "Connection details");
    expect(within(connection).getByText("1111 2222 3333 4444")).toBeTruthy();
    expect(within(connection).getByText("192.168.1.7")).toBeTruthy();

    const own = openDetails(list, PAIRED_THIS_DEVICE);
    expect(within(own).getByText("AB12 CD34 EF56 7890")).toBeTruthy();
    expect(within(own).getByText("192.168.1.5")).toBeTruthy();
    expect(within(own).queryByRole("button")).toBeNull();
    expect(within(openDetails(list, "How sync works")).getByText(PAIRED_LISTENING.on)).toBeTruthy();
  });

  it("calls a device with no known name by a plain label", async () => {
    renderApp(client(paired, { peer: { fingerprint: "1111 2222 3333 4444" } }), "settings");
    const list = await section();
    expect(await within(list).findByText(PAIRED_UNKNOWN_NAME)).toBeTruthy();
  });

  it("shows a device's own name as plain text, never as markup", async () => {
    const name = "<b>Admin</b><img src=x onerror=alert(1)>";
    renderApp(client(paired, { peer: { name, fingerprint: "1111 2222 3333 4444" } }), "settings");
    const list = await section();
    expect(await within(list).findByText(name)).toBeTruthy();
    expect(list.querySelector("img")).toBeNull();
    expect(list.querySelector("b")).toBeNull();
  });

  it("tests the connection on a click and says it is the paired device", async () => {
    renderApp(client(paired), "settings");
    const list = await section();
    expect(within(list).queryByRole("status")).toBeNull();
    fireEvent.click(within(openDetails(list, "Connection details")).getByRole("button", { name: "Test connection" }));
    expect((await within(list).findByRole("status")).textContent).toBe("Connected in 12 ms. It is the paired device.");
  });

  it.each([
    ["unreachable", TEST_FAILED.unreachable],
    ["not_trusted", TEST_FAILED.not_trusted],
    ["no_address", TEST_FAILED.no_address],
  ] as const)("says why a test failed (%s)", async (how, words) => {
    renderApp(client(paired, { test: how }), "settings");
    const list = await section();
    fireEvent.click(within(openDetails(list, "Connection details")).getByRole("button", { name: "Test connection" }));
    expect((await within(list).findByRole("status")).textContent).toBe(words);
  });

  it("lets a person type where the other device is, and shows it once saved", async () => {
    renderApp(client(paired, { peer: { name: "Pixel phone", fingerprint: "1111 2222 3333 4444" } }), "settings");
    const list = await section();
    const peer = await within(list).findByRole("listitem");
    const details = openDetails(openDetails(peer, "Connection details"), "Set its address by hand");
    expect(within(details).queryByText("Last seen at")).toBeNull();
    fireEvent.change(within(details).getByLabelText("Address of the other device"), { target: { value: "192.168.1.20" } });
    fireEvent.click(within(details).getByRole("button", { name: "Save address" }));
    expect((await within(list).findByRole("status")).textContent).toBe("Saved. Press Test connection to try it.");
    expect(await within(list).findByText("192.168.1.20")).toBeTruthy();
  });

  it("refuses an address that is not a private network address", async () => {
    renderApp(client(paired), "settings");
    const list = await section();
    const peer = await within(list).findByRole("listitem");
    const details = openDetails(openDetails(peer, "Connection details"), "Set its address by hand");
    fireEvent.change(within(details).getByLabelText("Address of the other device"), { target: { value: "8.8.8.8" } });
    fireEvent.click(within(details).getByRole("button", { name: "Save address" }));
    expect((await within(list).findByRole("alert")).textContent).toContain("not a private network address");
  });

  it("keeps Save address off until something is typed", async () => {
    renderApp(client(paired, { peer: { fingerprint: "1111 2222 3333 4444" } }), "settings");
    const list = await section();
    const peer = await within(list).findByRole("listitem");
    const details = openDetails(openDetails(peer, "Connection details"), "Set its address by hand");
    expect((within(details).getByRole("button", { name: "Save address" }) as HTMLButtonElement).disabled).toBe(true);
  });

  it("does not test by itself", async () => {
    renderApp(client(paired), "settings");
    const list = await section();
    await within(list).findAllByRole("listitem");
    await waitFor(() => expect(within(list).queryByRole("status")).toBeNull());
  });

  it("says when this device cannot listen", async () => {
    const c = client(paired);
    c.listPairedDevices = () => Promise.resolve({ listening: "unavailable", receivedUsed: 0, receivedLimit: 2000, devices: [{ fingerprint: "AB12 CD34 EF56 7890", thisDevice: true }] });
    renderApp(c, "settings");
    const list = await section();
    expect(await within(list).findByText(PAIRED_LISTENING.unavailable)).toBeTruthy();
  });
});

describe("Paired devices (phone Settings)", () => {
  it("prioritizes manual sync and keeps connection diagnostics under details", async () => {
    phone.start();
    renderMobile(client(paired), "home");
    fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
    const list = await section();
    expect(within(list).getByRole("button", { name: "Sync now" })).toBeTruthy();
    const details = within(list).getByText("Connection details").closest("details")!;
    expect(details.open).toBe(false);
    details.open = true;
    expect(await within(details).findByText("1111 2222 3333 4444")).toBeTruthy();
    fireEvent.click(within(list).getByRole("button", { name: "Test connection" }));
    expect((await within(list).findByRole("status")).textContent).toContain("It is the paired device");
  });
});

describe("Sync now (desktop Settings)", () => {
  const press = async () => {
    const list = await section();
    fireEvent.click(await within(list).findByRole("button", { name: "Sync now" }));
    return list;
  };

  it("says plainly that only new items sync, and that nothing is overwritten", async () => {
    renderApp(client(paired), "settings");
    const list = await section();
    expect(within(openDetails(list, "How sync works")).getByText(SYNC_SCOPE)).toBeTruthy();
  });

  it("shows how many received items this device keeps, and warns near and at the limit", async () => {
    const withUsed = (receivedUsed: number) => createPreviewClient({ distillation: NOTHING, syncStatus: paired, sync: { receivedUsed } });
    const first = renderApp(withUsed(12), "settings");
    let list = await section();
    const plain = within(openDetails(list, "How sync works")).getByText(receivedLine(12, 2000));
    expect(plain.textContent).not.toContain(RECEIVED_NEAR);
    first.unmount();
    const second = renderApp(withUsed(1700), "settings");
    list = await section();
    expect((await within(list).findByText(new RegExp(`^${receivedLine(1700, 2000)}`))).textContent).toContain(RECEIVED_NEAR);
    second.unmount();
    renderApp(withUsed(2000), "settings");
    list = await section();
    const full = await within(list).findByText(new RegExp(`^${receivedLine(2000, 2000)}`));
    expect(full.textContent).toContain(RECEIVED_FULL);
    expect(full.textContent).not.toContain(RECEIVED_NEAR);
  });

  it("says in plain words that sync is manual once a device is paired", async () => {
    renderApp(client(paired), "settings");
    await section();
    expect(screen.getByText("Open Arthur on both devices and connect them to the same Wi-Fi.")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Sync now" })).toBeTruthy();
  });

  it("shows that it is syncing, then what moved, and refreshes Last sync", async () => {
    renderApp(client(paired), "settings");
    expect(await screen.findByText("Never")).toBeTruthy();
    const list = await press();
    expect((await within(list).findByRole("status")).textContent).toBe(SYNC_RUNNING);
    expect((await within(list).findByText("Done. 2 new here, 0 sent to the other device.", {}, { timeout: 4000 })).textContent).toBeTruthy();
    // The status line is read again and now shows a date.
    await waitFor(() => expect(screen.getByText("2026-11-10")).toBeTruthy());
    expect(within(list).getByRole("button", { name: "Sync now" })).toBeTruthy();
  });

  it("says so when nothing was new on either device", async () => {
    renderApp(client(paired, undefined, { end: { state: "done", received: 0, sent: 0, needsAttention: false } }), "settings");
    const list = await press();
    expect(await within(list).findByText("Done. Nothing new on either device.", {}, { timeout: 4000 })).toBeTruthy();
  });

  it("says when something needs a look and that nothing was overwritten", async () => {
    renderApp(client(paired, undefined, { end: { state: "done", received: 1, sent: 1, needsAttention: true } }), "settings");
    const list = await press();
    const done = await within(list).findByText(/^Done\. 1 new here/, {}, { timeout: 4000 });
    expect(done.textContent).toContain(SYNC_ATTENTION);
  });

  it.each([
    ["unreachable", SYNC_RUN_FAILED.unreachable],
    ["not_trusted", SYNC_RUN_FAILED.not_trusted],
    ["too_large", SYNC_RUN_FAILED.too_large],
  ] as const)("says why a sync failed (%s)", async (reason, words) => {
    renderApp(client(paired, undefined, { end: { state: "failed", reason } }), "settings");
    const list = await press();
    expect(await within(list).findByText(words, {}, { timeout: 4000 })).toBeTruthy();
  });

  it("does not start by itself", async () => {
    renderApp(client(paired), "settings");
    const list = await section();
    await within(list).findAllByRole("listitem");
    expect(within(list).queryByText(SYNC_RUNNING)).toBeNull();
  });
});


describe("Remove paired device", () => {
  it.each(["desktop", "mobile"] as const)("confirms removal and refreshes the paired count on %s", async (variant) => {
    const c = client(paired);
    const remove = vi.spyOn(c, "removePairedDevice");
    if (variant === "mobile") {
      phone.start();
      renderMobile(c, "home");
      fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
    } else renderApp(c, "settings");
    const list = await section();
    fireEvent.click(within(list).getByRole("button", { name: "Remove device" }));
    expect(remove).not.toHaveBeenCalled();
    expect(within(list).getByText(/Already received items will stay/).textContent).toContain("Pixel phone");
    fireEvent.click(within(list).getByRole("button", { name: "Cancel" }));
    expect(remove).not.toHaveBeenCalled();
    expect(within(list).queryByRole("button", { name: "Confirm removal" })).toBeNull();
    fireEvent.click(within(list).getByRole("button", { name: "Remove device" }));
    fireEvent.click(within(list).getByRole("button", { name: "Confirm removal" }));
    await waitFor(() => expect(screen.queryByRole("heading", { name: "Paired devices" })).toBeNull());
    expect(remove).toHaveBeenCalledExactlyOnceWith("1111 2222 3333 4444");
    expect((await c.getSyncStatus()).pairedDevices).toBe(0);
  });

  it("keeps the device and allows retry when removal fails", async () => {
    const c = client(paired);
    const remove = vi.spyOn(c, "removePairedDevice").mockRejectedValueOnce(new Error("Could not remove the device. Try again."));
    renderApp(c, "settings");
    const list = await section();
    fireEvent.click(within(list).getByRole("button", { name: "Remove device" }));
    fireEvent.click(within(list).getByRole("button", { name: "Confirm removal" }));
    expect((await within(list).findByRole("alert")).textContent).toContain("Could not remove");
    expect(within(list).getByText("Pixel phone")).toBeTruthy();
    fireEvent.click(within(list).getByRole("button", { name: "Confirm removal" }));
    await waitFor(() => expect(screen.queryByRole("heading", { name: "Paired devices" })).toBeNull());
    expect(remove).toHaveBeenCalledTimes(2);
  });
});

describe("Reconnect a removed device", () => {
  it.each(["desktop", "mobile"] as const)("lists the removed device and brings it back on %s", async (variant) => {
    const c = client(paired);
    const reconnect = vi.spyOn(c, "reconnectPairedDevice");
    if (variant === "mobile") {
      phone.start();
      renderMobile(c, "home");
      fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
    } else renderApp(c, "settings");
    const list = await section();
    fireEvent.click(within(list).getByRole("button", { name: "Remove device" }));
    fireEvent.click(within(list).getByRole("button", { name: "Confirm removal" }));
    await waitFor(() => expect(screen.queryByRole("heading", { name: "Paired devices" })).toBeNull());
    const removed = await screen.findByRole("region", { name: "Removed devices" });
    expect(within(removed).getByText("Pixel phone")).toBeTruthy();
    expect(within(removed).queryByRole("button", { name: "Sync now" })).toBeNull();
    expect(reconnect).not.toHaveBeenCalled();
    fireEvent.click(within(removed).getByRole("button", { name: "Reconnect" }));
    await waitFor(() => expect(screen.queryByRole("region", { name: "Removed devices" })).toBeNull());
    const back = await section();
    expect(within(back).getByText("Pixel phone")).toBeTruthy();
    expect(within(back).getByRole("button", { name: "Sync now" })).toBeTruthy();
    expect(reconnect).toHaveBeenCalledExactlyOnceWith("1111 2222 3333 4444");
    expect((await c.getSyncStatus()).pairedDevices).toBe(1);
  });

  it("keeps the device listed as removed and allows a retry when reconnecting fails", async () => {
    const c = client(paired);
    const reconnect = vi.spyOn(c, "reconnectPairedDevice").mockRejectedValueOnce(new Error("Could not reconnect the device. Try again."));
    renderApp(c, "settings");
    const list = await section();
    fireEvent.click(within(list).getByRole("button", { name: "Remove device" }));
    fireEvent.click(within(list).getByRole("button", { name: "Confirm removal" }));
    const removed = await screen.findByRole("region", { name: "Removed devices" });
    fireEvent.click(within(removed).getByRole("button", { name: "Reconnect" }));
    expect((await within(removed).findByRole("alert")).textContent).toContain("Could not reconnect");
    expect(within(removed).getByText("Pixel phone")).toBeTruthy();
    fireEvent.click(within(removed).getByRole("button", { name: "Reconnect" }));
    await waitFor(() => expect(screen.queryByRole("region", { name: "Removed devices" })).toBeNull());
    expect(reconnect).toHaveBeenCalledTimes(2);
  });

  it("tells the person that removing can be undone", async () => {
    renderApp(client(paired), "settings");
    const list = await section();
    fireEvent.click(within(list).getByRole("button", { name: "Remove device" }));
    expect(within(list).getByText(/You can reconnect it later/).textContent).toContain("Pixel phone");
  });
});
