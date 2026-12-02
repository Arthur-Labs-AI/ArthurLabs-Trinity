import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { createPreviewClient, type PreviewClientOptions } from "../../client/preview-client";
import { renderMobile, TEXT, TWO_OBJECTS } from "../../test/render";
import { usePhoneViewport } from "../../test/viewport";

const phone = usePhoneViewport(390);
async function captureClient(options: PreviewClientOptions = {}) {
  const base = createPreviewClient({ distillation: TWO_OBJECTS, ai: { setupCompleted: true, credentials: [] }, ...options });
  await base.setVoiceRecognitionMode("system");
  return { ...base, kind: "mobile" as const };
}
async function settings() {
  fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
  return screen.findByRole("region", { name: "Settings" });
}

describe("Mobile capture device", () => {
  it("saves text after speech setup without processing credentials or automatic processing, even with old AI keys", async () => {
    phone.start();
    const client = await captureClient({ ai: { setupCompleted: true, credentials: ["openai", "drex"] } });
    const distill = vi.spyOn(client, "distillCapture");
    const credential = vi.spyOn(client, "setCredential");
    renderMobile(client);
    expect(await screen.findByRole("heading", { name: "Capture your thoughts." })).toBeTruthy();
    expect(screen.queryByRole("list", { name: "Setup progress" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Connect AI" })).toBeNull();
    expect(within(screen.getByRole("navigation", { name: "Primary" })).getAllByRole("button")).toHaveLength(5);
    fireEvent.click(screen.getByRole("button", { name: "Type a thought" }));
    fireEvent.change(screen.getByLabelText("Thought"), { target: { value: "A capture to process on my computer" } });
    fireEvent.submit(screen.getByRole("form", { name: "Capture a thought" }));
    await waitFor(async () => expect(await client.listCaptures()).toHaveLength(1));
    expect(await screen.findByText("A capture to process on my computer")).toBeTruthy();
    expect(distill).not.toHaveBeenCalled();
    expect(credential).not.toHaveBeenCalled();
    expect(screen.queryByRole("button", { name: /Organize capture/ })).toBeNull();
    expect(screen.queryByRole("button", { name: /Ask about/ })).toBeNull();
  });

  it("offers only the STT key in Cloud mode and preserves it when switching to offline", async () => {
    phone.start();
    const client = await captureClient();
    const credential = vi.spyOn(client, "setCredential");
    renderMobile(client);
    const page = await settings();
    expect(within(page).queryByRole("group", { name: "OpenAI" })).toBeNull();
    expect(within(page).queryByRole("heading", { name: "Semantic Recall" })).toBeNull();
    expect(within(page).queryByRole("heading", { name: "Thought Evolution" })).toBeNull();
    expect(within(page).queryByText("Default embedding model")).toBeNull();
    const mode = await within(page).findByRole("combobox", { name: "Speech recognition" });
    fireEvent.change(mode, { target: { value: "cloud" } });
    const provider = await within(page).findByRole("group", { name: "OpenAI" });
    expect(within(page).queryByRole("group", { name: "Drex" })).toBeNull();
    expect(within(page).queryByRole("group", { name: "OpenCode Go" })).toBeNull();
    fireEvent.click(within(provider).getByRole("button", { name: "Add key" }));
    fireEvent.change(within(provider).getByLabelText("OpenAI API key"), { target: { value: "test-openai-secret" } });
    fireEvent.click(within(provider).getByRole("button", { name: "Save key" }));
    await within(provider).findByRole("button", { name: "Change key" });
    expect(credential).toHaveBeenCalledExactlyOnceWith("openai", "test-openai-secret");
    fireEvent.change(mode, { target: { value: "local" } });
    await within(page).findByRole("button", { name: "Download model" });
    expect(within(page).queryByRole("group", { name: "OpenAI" })).toBeNull();
    expect((await client.getAiConfig()).providers.find((provider) => provider.id === "openai")?.hasCredential).toBe(true);
    expect(within(page).getByRole("heading", { name: "Sync" })).toBeTruthy();
  });

  it("records speech as a raw capture without organizing it", async () => {
    phone.start();
    const client = await captureClient({ ai: { credentials: ["openai"] }, voice: { transcript: () => "Voice idea for the computer" } });
    const distill = vi.spyOn(client, "distillCapture");
    renderMobile(client);
    fireEvent.click(await screen.findByRole("button", { name: "Speak" }));
    const recording = await screen.findByRole("dialog", { name: "Recording" });
    fireEvent.click(await within(recording).findByRole("button", { name: "Stop and save" }));
    expect(await screen.findByText("Voice idea for the computer")).toBeTruthy();
    expect((await client.listCaptures())[0]?.source).toBe("voice");
    expect(distill).not.toHaveBeenCalled();
  });

  it("keeps capture history accessible and removes project embedding setup", async () => {
    phone.start();
    const client = await captureClient();
    for (let i = 0; i < 10; i++) await client.createCapture({ source: "text", content: `Saved thought ${i}` });
    renderMobile(client);
    expect(await screen.findByText("Saved thought 9")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Show more captures" }));
    expect(await screen.findByText("Saved thought 0")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: /Project: Inbox/ }));
    const projects = await screen.findByRole("dialog", { name: "Projects" });
    expect(within(projects).queryByRole("button", { name: "Graph setup" })).toBeNull();
    expect(within(projects).queryByRole("button", { name: "New project" })).toBeNull();
  });

  it("shows ideas and connections made on the computer, with no way to generate them", async () => {
    phone.start();
    const client = await captureClient();
    const capture = await client.createCapture({ source: "text", content: TEXT });
    const [first, second] = await client.distillCapture(capture.id).then(() => client.listKnowledgeObjects());
    await client.createRelation({ kind: "depends_on", sourceObjectId: first!.id, targetObjectId: second!.id });
    const distill = vi.spyOn(client, "distillCapture");
    const infer = vi.spyOn(client, "inferRelations");
    renderMobile(client);
    const tabs = () => within(screen.getByRole("navigation", { name: "Primary" }));
    expect((await screen.findAllByText("Improve capture screen")).length).toBeGreaterThan(0);

    fireEvent.click(tabs().getByRole("button", { name: "Ideas" }));
    const ideas = await screen.findByRole("list", { name: "Ideas" });
    expect(within(ideas).getByText("Email Ignatov")).toBeTruthy();

    fireEvent.click(tabs().getByRole("button", { name: "Connections" }));
    expect(await screen.findByRole("list", { name: "Connections" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: /Find connections|Connect All/ })).toBeNull();

    fireEvent.click(tabs().getByRole("button", { name: "Ideas" }));
    fireEvent.click(within(await screen.findByRole("list", { name: "Ideas" })).getByText("Email Ignatov"));
    expect(await screen.findByRole("heading", { name: "Connections" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: /Find connections/ })).toBeNull();
    expect(screen.queryByRole("button", { name: /Organize/ })).toBeNull();

    expect(distill).not.toHaveBeenCalled();
    expect(infer).not.toHaveBeenCalled();
  });

  it("keeps the evolution tab and keeps asking and AI settings off the phone", async () => {
    phone.start();
    const client = await captureClient();
    renderMobile(client);
    const tabs = within(await screen.findByRole("navigation", { name: "Primary" }));
    fireEvent.click(tabs.getByRole("button", { name: "Evolution" }));
    expect(await screen.findByRole("heading", { name: "Evolution" })).toBeTruthy();
    fireEvent.click(tabs.getByRole("button", { name: "Connections" }));
    expect(await screen.findByText(/organized on your computer/i)).toBeTruthy();
    expect(screen.queryByRole("button", { name: /Ask / })).toBeNull();
  });
});
