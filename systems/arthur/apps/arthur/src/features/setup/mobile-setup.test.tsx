import { fireEvent, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { createPreviewClient } from "../../client/preview-client";
import { NOTHING, deferred, renderMobile } from "../../test/render";
import { usePhoneViewport } from "../../test/viewport";

const phone = usePhoneViewport(390);
async function freshMobile() {
  const base = createPreviewClient({ distillation: NOTHING, ai: { setupCompleted: false, credentials: [] } });
  await base.setVoiceRecognitionMode("system");
  return { ...base, kind: "mobile" as const };
}

describe("Mobile speech onboarding", () => {
  it.each(["system", "local", "cloud"] as const)("sets up %s and opens capture without desktop providers", async (mode) => {
    phone.start();
    const client = await freshMobile();
    const saveKey = vi.spyOn(client, "setCredential");
    const embedding = vi.spyOn(client, "setDefaultGraphEmbedding");
    const project = vi.spyOn(client, "createProject");
    const view = renderMobile(client);
    expect(await screen.findByRole("heading", { name: "Choose speech recognition" })).toBeTruthy();
    const selector = await screen.findByRole<HTMLSelectElement>("combobox", { name: "Speech recognition" });
    expect(Array.from(selector.options, (option) => option.value)).toEqual(["system", "local", "cloud"]);
    fireEvent.change(selector, { target: { value: mode } });
    if (mode === "local") {
      const download = await screen.findByRole("button", { name: "Download model" });
      expect((screen.getByRole("button", { name: "Continue" }) as HTMLButtonElement).disabled).toBe(true);
      fireEvent.click(download);
      await screen.findByRole("button", { name: "Delete model" });
    } else if (mode === "cloud") {
      const key = await screen.findByLabelText("OpenAI API key");
      expect((screen.getByRole("button", { name: "Continue" }) as HTMLButtonElement).disabled).toBe(true);
      fireEvent.change(key, { target: { value: "test-openai-secret" } });
      fireEvent.click(screen.getByRole("button", { name: "Save key" }));
      await screen.findByText("Cloud speech recognition is configured.");
    }
    expect(screen.queryByLabelText("Drex API key")).toBeNull();
    expect(screen.queryByLabelText("OpenCode Go API key")).toBeNull();
    await waitFor(() => expect((screen.getByRole("button", { name: "Continue" }) as HTMLButtonElement).disabled).toBe(false));
    fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    expect(await screen.findByRole("heading", { name: "Capture your thoughts." })).toBeTruthy();
    expect((await client.getVoiceRecognition()).mode).toBe(mode);
    expect((await client.getAiConfig()).setupCompleted).toBe(true);
    expect(saveKey).toHaveBeenCalledTimes(mode === "cloud" ? 1 : 0);
    expect(embedding).not.toHaveBeenCalled();
    expect(project).not.toHaveBeenCalled();
    view.unmount();
    renderMobile(client);
    expect(await screen.findByRole("heading", { name: "Capture your thoughts." })).toBeTruthy();
    expect(screen.queryByRole("heading", { name: "Choose speech recognition" })).toBeNull();
    expect((await client.getVoiceRecognition()).mode).toBe(mode);
  });

  it("can defer cloud setup and save text without a key", async () => {
    phone.start();
    const client = await freshMobile();
    renderMobile(client);
    const selector = await screen.findByRole("combobox", { name: "Speech recognition" });
    fireEvent.change(selector, { target: { value: "cloud" } });
    await screen.findByLabelText("OpenAI API key");
    await waitFor(() => expect((screen.getByRole("button", { name: "Use typing for now" }) as HTMLButtonElement).disabled).toBe(false));
    fireEvent.click(screen.getByRole("button", { name: "Use typing for now" }));
    const thought = await screen.findByLabelText("Thought");
    fireEvent.change(thought, { target: { value: "A thought without speech credentials" } });
    fireEvent.submit(screen.getByRole("form", { name: "Capture a thought" }));
    expect(await screen.findByText("A thought without speech credentials")).toBeTruthy();
    expect((await client.getAiConfig()).providers.every((provider) => !provider.hasCredential)).toBe(true);
  });

  it("waits for the selected mode to be saved before finishing", async () => {
    phone.start();
    const client = await freshMobile();
    const gate = deferred();
    const select = client.setVoiceRecognitionMode;
    vi.spyOn(client, "setVoiceRecognitionMode").mockImplementation(async (mode) => { await gate.promise; return select(mode); });
    const complete = vi.spyOn(client, "completeSetup");
    renderMobile(client);
    const selector = await screen.findByRole("combobox", { name: "Speech recognition" });
    fireEvent.change(selector, { target: { value: "local" } });
    expect((screen.getByRole("button", { name: "Continue" }) as HTMLButtonElement).disabled).toBe(true);
    expect((screen.getByRole("button", { name: "Use typing for now" }) as HTMLButtonElement).disabled).toBe(true);
    expect(complete).not.toHaveBeenCalled();
    gate.resolve(undefined);
    await screen.findByRole("button", { name: "Download model" });
    await waitFor(() => expect((screen.getByRole("button", { name: "Use typing for now" }) as HTMLButtonElement).disabled).toBe(false));
    fireEvent.click(screen.getByRole("button", { name: "Use typing for now" }));
    expect(await screen.findByRole("heading", { name: "Capture your thoughts." })).toBeTruthy();
    expect((await client.getVoiceRecognition()).mode).toBe("local");
  });
});
