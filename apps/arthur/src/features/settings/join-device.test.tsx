import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { SyncStatus } from "@arthur/contracts";
import { createPreviewClient, type PreviewJoinOptions } from "../../client/preview-client";
import { NOTHING, renderApp, renderMobile } from "../../test/render";
import { usePhoneViewport } from "../../test/viewport";
import { JOIN_ENDED, JOIN_FAILED, JOIN_INTRO, JOIN_WAITING } from "./JoinDevice";
import { SYNC_ON_NOTE_JOIN } from "./SyncSettings";

const phone = usePhoneViewport(390);
const ready = { enabled: true, journal: "active", pairing: "available", pairedDevices: 0, lastSyncAt: null } satisfies SyncStatus;
const CODE = "ARTHUR1:00AABBCC";
const client = (syncStatus: SyncStatus, join?: PreviewJoinOptions) => createPreviewClient({ distillation: NOTHING, syncStatus, join });
const openSettings = async () => {
  fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
  return (await screen.findByRole("heading", { name: "Join another device" })).closest("section") as HTMLElement;
};
const paste = (section: HTMLElement, code = CODE) => fireEvent.change(within(section).getByLabelText("Code from the other device"), { target: { value: code } });

describe("Join another device (phone Settings)", () => {
  it("is absent while this device cannot join", async () => {
    phone.start();
    renderMobile(client({ ...ready, enabled: false, pairing: "unavailable" }), "home");
    fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
    await screen.findByRole("heading", { name: "Sync" });
    expect(screen.queryByRole("heading", { name: "Join another device" })).toBeNull();
  });

  it("explains the steps and keeps Join off until a code is pasted", async () => {
    phone.start();
    renderMobile(client(ready), "home");
    const section = await openSettings();
    expect(within(section).getByText(JOIN_INTRO)).toBeTruthy();
    expect(screen.getByText(new RegExp(SYNC_ON_NOTE_JOIN))).toBeTruthy();
    expect((within(section).getByLabelText("Name for this device") as HTMLInputElement).value).toBe("My phone");
    const join = within(section).getByRole("button", { name: "Join" }) as HTMLButtonElement;
    expect(join.disabled).toBe(true);
    paste(section);
    expect(join.disabled).toBe(false);
  });

  it("waits for approval, then says the device joined and counts the group", async () => {
    phone.start();
    renderMobile(client(ready, { answer: "paired" }), "home");
    const section = await openSettings();
    paste(section);
    fireEvent.click(within(section).getByRole("button", { name: "Join" }));
    await within(section).findByText(JOIN_ENDED.paired as string);
    await waitFor(() => expect(screen.getByText("1 paired")).toBeTruthy());
    // The result stays, and there is nothing left to press.
    expect(within(section).queryByRole("button")).toBeNull();
    expect(within(section).queryByLabelText("Code from the other device")).toBeNull();
  });

  it("shows the waiting message while connecting, and cancelling ends it", async () => {
    phone.start();
    renderMobile(client(ready), "home");
    const section = await openSettings();
    paste(section);
    fireEvent.click(within(section).getByRole("button", { name: "Join" }));
    await within(section).findByText(JOIN_WAITING);
    expect(within(section).queryByLabelText("Code from the other device")).toBeNull();
    fireEvent.click(within(section).getByRole("button", { name: "Cancel" }));
    await within(section).findByText(JOIN_ENDED.cancelled as string);
    expect(within(section).getByRole("button", { name: "Try again" })).toBeTruthy();
  });

  it("says when the other device refused, and nothing was joined", async () => {
    phone.start();
    renderMobile(client(ready, { answer: "rejected" }), "home");
    const section = await openSettings();
    paste(section);
    fireEvent.click(within(section).getByRole("button", { name: "Join" }));
    await within(section).findByText(JOIN_ENDED.rejected as string);
    expect(screen.getByText("None paired")).toBeTruthy();
  });

  it("explains why a join failed", async () => {
    phone.start();
    renderMobile(client(ready, { answer: "failed" }), "home");
    const section = await openSettings();
    paste(section);
    fireEvent.click(within(section).getByRole("button", { name: "Join" }));
    await within(section).findByText(JOIN_FAILED.unreachable);
    expect(within(section).getByRole("button", { name: "Try again" })).toBeTruthy();
  });

  it("shows the reason when the code is not valid", async () => {
    phone.start();
    renderMobile(client(ready), "home");
    const section = await openSettings();
    paste(section, "not a code");
    fireEvent.click(within(section).getByRole("button", { name: "Join" }));
    expect((await within(section).findByRole("alert")).textContent).toContain("not valid");
    expect(within(section).getByRole("button", { name: "Join" })).toBeTruthy();
  });

  it("is not offered on the desktop, which adds devices instead", async () => {
    renderApp(client(ready), "settings");
    await screen.findByRole("heading", { name: "Add a device" });
    expect(screen.queryByRole("heading", { name: "Join another device" })).toBeNull();
  });
});
