import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { SyncStatus } from "@arthur/contracts";
import { createPreviewClient } from "../../client/preview-client";
import { PairingError } from "../../client/arthur-client";
import { NOTHING, renderApp } from "../../test/render";
import { ADD_DEVICE_APPROVE_NOTE, ADD_DEVICE_ENDED, ADD_DEVICE_INTRO, clock } from "./AddDevice";

const ready = { enabled: true, journal: "active", pairing: "available", pairedDevices: 0, lastSyncAt: null } satisfies SyncStatus;
const client = (syncStatus: SyncStatus, asks?: { name: string; fingerprint: string }) => createPreviewClient({ distillation: NOTHING, syncStatus, pairing: { asks } });
const section = () => screen.findByRole("region", { name: "Add a device" });

describe("Add a device (desktop Settings)", () => {
  it("is absent while this device cannot add another one", async () => {
    renderApp(client({ ...ready, enabled: false, pairing: "unavailable" }), "settings");
    await screen.findByRole("heading", { name: "Sync" });
    expect(screen.queryByRole("region", { name: "Add a device" })).toBeNull();
  });

  it("offers one action to pair a phone on the same network", async () => {
    renderApp(client(ready), "settings");
    const add = await section();
    expect(within(add).getByText(ADD_DEVICE_INTRO)).toBeTruthy();
    expect(within(add).getAllByRole("button")).toHaveLength(1);
    expect(within(add).getByRole("heading", { name: "No devices paired" })).toBeTruthy();
  });

  it("shows the code and a countdown while waiting, and cancelling ends it", async () => {
    renderApp(client(ready), "settings");
    const add = await section();
    fireEvent.click(within(add).getByRole("button", { name: "Add a device" }));
    const qr = await within(add).findByRole("img", { name: "Pairing QR code" });
    expect(qr.getAttribute("src")).toMatch(/^data:image\/gif;base64,/);
    const details = within(add).getByText("Show text code").closest("details")!;
    expect(details.open).toBe(false);
    details.open = true;
    const code = (await within(add).findByLabelText("Pairing code")) as HTMLTextAreaElement;
    expect(code.value).toBe("ARTHUR1:PREVIEW");
    expect(code.readOnly).toBe(true);
    expect(within(add).getByRole("timer").textContent).toBe("Expires in 5:00");
    expect(within(add).queryByText(ADD_DEVICE_INTRO)).toBeNull();
    fireEvent.click(within(add).getByRole("button", { name: "Cancel" }));
    await within(add).findByText(ADD_DEVICE_ENDED.cancelled as string);
    expect(within(add).queryByRole("img", { name: "Pairing QR code" })).toBeNull();
    expect(within(add).queryByLabelText("Pairing code")).toBeNull();
    // A cancelled code is gone: a new one needs a new start.
    expect(within(add).getByRole("button", { name: "Add another device" })).toBeTruthy();
  });

  it("asks the person to approve a device by its name and key fingerprint, and counts it once approved", async () => {
    renderApp(client(ready, { name: "Pixel phone", fingerprint: "AB12CD34EF56" }), "settings");
    const add = await section();
    fireEvent.click(within(add).getByRole("button", { name: "Add a device" }));
    const ask = await within(add).findByRole("group", { name: "Approve this device" });
    expect(within(ask).getByText(ADD_DEVICE_APPROVE_NOTE)).toBeTruthy();
    expect(within(ask).getByText("Pixel phone")).toBeTruthy();
    expect(within(ask).getByText("AB12 CD34 EF56")).toBeTruthy();
    fireEvent.click(within(ask).getByRole("button", { name: "Approve" }));
    await within(add).findByText(ADD_DEVICE_ENDED.paired as string);
    await waitFor(() => expect(screen.getByRole("button", { name: "Sync now" })).toBeTruthy());
    expect(within(add).queryByLabelText("Pairing code")).toBeNull();
  });

  it("refusing says nothing was shared and adds nothing", async () => {
    renderApp(client(ready, { name: "Pixel phone", fingerprint: "AB12CD34EF56" }), "settings");
    const add = await section();
    fireEvent.click(within(add).getByRole("button", { name: "Add a device" }));
    const ask = await within(add).findByRole("group", { name: "Approve this device" });
    fireEvent.click(within(ask).getByRole("button", { name: "Refuse" }));
    await within(add).findByText(ADD_DEVICE_ENDED.rejected as string);
    expect(screen.queryByRole("button", { name: "Sync now" })).toBeNull();
  });

  it("shows a device's own name as plain text, never as markup", async () => {
    renderApp(client(ready, { name: "<b>Admin</b><img src=x onerror=alert(1)>", fingerprint: "AB12CD34EF56" }), "settings");
    const add = await section();
    fireEvent.click(within(add).getByRole("button", { name: "Add a device" }));
    const ask = await within(add).findByRole("group", { name: "Approve this device" });
    expect(within(ask).getByText("<b>Admin</b><img src=x onerror=alert(1)>")).toBeTruthy();
    expect(ask.querySelector("img")).toBeNull();
    expect(ask.querySelector("b")).toBeNull();
  });

  it("shows the reason when starting fails", async () => {
    const c = client(ready);
    c.startPairing = () => Promise.reject(new PairingError("no_address", "This computer is not on a local network, so another device cannot reach it."));
    renderApp(c, "settings");
    const add = await section();
    fireEvent.click(within(add).getByRole("button", { name: "Add a device" }));
    expect((await within(add).findByRole("alert")).textContent).toContain("not on a local network");
    expect(within(add).getByRole("button", { name: "Add a device" })).toBeTruthy();
  });

  it.each([
    ["invitation_limit", "Eight pairing codes have been created since Arthur started. Restart Arthur to create another code."],
    ["locked", "Pairing is locked after too many unsuccessful connection attempts."],
  ] as const)("explains %s without hiding the retry action", async (code, message) => {
    const c = client(ready);
    c.startPairing = () => Promise.reject(new PairingError(code, message));
    renderApp(c, "settings");
    const add = await section();
    fireEvent.click(within(add).getByRole("button", { name: "Add a device" }));
    expect((await within(add).findByRole("alert")).textContent).toBe(message);
    expect(within(add).getByRole("button", { name: "Add a device" })).toBeTruthy();
  });

  it("formats the countdown as minutes and seconds", () => {
    expect([clock(300), clock(65), clock(9), clock(0)]).toEqual(["5:00", "1:05", "0:09", "0:00"]);
  });
});
