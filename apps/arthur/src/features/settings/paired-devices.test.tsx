import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { SyncStatus } from "@arthur/contracts";
import { createPreviewClient, type PreviewLinkOptions } from "../../client/preview-client";
import { NOTHING, renderApp, renderMobile } from "../../test/render";
import { usePhoneViewport } from "../../test/viewport";
import { groupFingerprint } from "./fingerprint";
import { PAIRED_LISTENING, PAIRED_THIS_DEVICE, PAIRED_UNKNOWN_NAME, TEST_FAILED } from "./PairedDevices";

const phone = usePhoneViewport(390);
const paired = { enabled: true, journal: "active", pairing: "available", pairedDevices: 1, lastSyncAt: null } satisfies SyncStatus;
const client = (syncStatus: SyncStatus, link?: PreviewLinkOptions) => createPreviewClient({ distillation: NOTHING, syncStatus, link });
const section = () => screen.findByRole("heading", { name: "Paired devices" }).then((h) => h.closest("section") as HTMLElement);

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

  it("lists this device first and each other device with its name and key fingerprint", async () => {
    renderApp(client(paired), "settings");
    const list = await section();
    const items = await within(list).findAllByRole("listitem");
    expect(items).toHaveLength(2);
    expect(within(items[0]!).getByText(PAIRED_THIS_DEVICE)).toBeTruthy();
    expect(within(items[0]!).getByText("AB12 CD34 EF56 7890")).toBeTruthy();
    // This device shows its own address so it can be typed on the other device.
    expect(within(items[0]!).getByText("Address")).toBeTruthy();
    expect(within(items[0]!).getByText("192.168.1.5")).toBeTruthy();
    expect(within(items[0]!).queryByRole("button")).toBeNull();
    expect(within(items[1]!).getByText("Pixel phone")).toBeTruthy();
    expect(within(items[1]!).getByText("1111 2222 3333 4444")).toBeTruthy();
    expect(within(items[1]!).getByText("192.168.1.7")).toBeTruthy();
    expect(within(list).getByText(PAIRED_LISTENING.on)).toBeTruthy();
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
    fireEvent.click(await within(list).findByRole("button", { name: "Test connection" }));
    expect((await within(list).findByRole("status")).textContent).toBe("Connected in 12 ms. It is the paired device.");
  });

  it.each([
    ["unreachable", TEST_FAILED.unreachable],
    ["not_trusted", TEST_FAILED.not_trusted],
    ["no_address", TEST_FAILED.no_address],
  ] as const)("says why a test failed (%s)", async (how, words) => {
    renderApp(client(paired, { test: how }), "settings");
    const list = await section();
    fireEvent.click(await within(list).findByRole("button", { name: "Test connection" }));
    expect((await within(list).findByRole("status")).textContent).toBe(words);
  });

  it("lets a person type where the other device is, and shows it once saved", async () => {
    renderApp(client(paired, { peer: { name: "Pixel phone", fingerprint: "1111 2222 3333 4444" } }), "settings");
    const list = await section();
    const items = await within(list).findAllByRole("listitem");
    expect(within(items[1]!).queryByText("Last seen at")).toBeNull();
    fireEvent.change(within(items[1]!).getByLabelText("Address of the other device"), { target: { value: "192.168.1.20" } });
    fireEvent.click(within(items[1]!).getByRole("button", { name: "Save address" }));
    expect((await within(list).findByRole("status")).textContent).toBe("Saved. Press Test connection to try it.");
    expect(await within(list).findByText("192.168.1.20")).toBeTruthy();
  });

  it("refuses an address that is not a private network address", async () => {
    renderApp(client(paired), "settings");
    const list = await section();
    const items = await within(list).findAllByRole("listitem");
    fireEvent.change(within(items[1]!).getByLabelText("Address of the other device"), { target: { value: "8.8.8.8" } });
    fireEvent.click(within(items[1]!).getByRole("button", { name: "Save address" }));
    expect((await within(list).findByRole("alert")).textContent).toContain("not a private network address");
  });

  it("keeps Save address off until something is typed", async () => {
    renderApp(client(paired, { peer: { fingerprint: "1111 2222 3333 4444" } }), "settings");
    const list = await section();
    const items = await within(list).findAllByRole("listitem");
    expect((within(items[1]!).getByRole("button", { name: "Save address" }) as HTMLButtonElement).disabled).toBe(true);
  });

  it("does not test by itself", async () => {
    renderApp(client(paired), "settings");
    const list = await section();
    await within(list).findAllByRole("listitem");
    await waitFor(() => expect(within(list).queryByRole("status")).toBeNull());
  });

  it("says when this device cannot listen", async () => {
    const c = client(paired);
    c.listPairedDevices = () => Promise.resolve({ listening: "unavailable", devices: [{ fingerprint: "AB12 CD34 EF56 7890", thisDevice: true }] });
    renderApp(c, "settings");
    const list = await section();
    expect(await within(list).findByText(PAIRED_LISTENING.unavailable)).toBeTruthy();
  });
});

describe("Paired devices (phone Settings)", () => {
  it("shows the same list and test on the phone", async () => {
    phone.start();
    renderMobile(client(paired), "home");
    fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
    const list = await section();
    expect(await within(list).findByText("1111 2222 3333 4444")).toBeTruthy();
    fireEvent.click(within(list).getByRole("button", { name: "Test connection" }));
    expect((await within(list).findByRole("status")).textContent).toContain("It is the paired device");
  });
});
