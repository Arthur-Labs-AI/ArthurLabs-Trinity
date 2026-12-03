import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { AiSetupError } from "../../client/arthur-client";
import { createPreviewClient, type PreviewClientOptions } from "../../client/preview-client";
import { NOTHING, TEXT, renderApp, renderMobile } from "../../test/render";
import { usePhoneViewport } from "../../test/viewport";

const phone = usePhoneViewport(390);
const SECRET = "test-openai-secret";

const fresh = (options: PreviewClientOptions = {}) => createPreviewClient({ distillation: NOTHING, ai: { setupCompleted: false, credentials: [] }, ...options });
const mobileFresh = (options: PreviewClientOptions = {}) => {
  phone.start();
  const client = { ...fresh(options), kind: "mobile" as const };
  renderMobile(client);
  return client;
};

it("requires desktop Cloud consent before switching away from the bundled Offline model", async () => {
  const client = {
    ...createPreviewClient({ distillation: NOTHING }),
    kind: "desktop" as const,
    getVoiceRecognition: async () => ({ mode: "local" as const, modelState: "ready" as const, modelBundled: true, receivedBytes: 1, totalBytes: 1 }),
  };
  const selectMode = vi.spyOn(client, "setVoiceRecognitionMode");
  renderApp(client, "settings");
  const mode = await screen.findByRole("combobox", { name: "Speech recognition" });
  expect(within(mode).getByRole("option", { name: "Offline (Whisper)" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Delete model" })).toBeNull();
  fireEvent.change(mode, { target: { value: "cloud" } });
  expect(screen.getByText(/recording is sent to OpenAI/)).toBeTruthy();
  expect(selectMode).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Allow OpenAI transcription" }));
  await waitFor(() => expect(selectMode).toHaveBeenCalledWith("cloud"));
});

describe("first-run Setup", () => {
  it("starts with System One before opening the workspace", async () => {
    renderApp(fresh());
    expect(await screen.findByRole("heading", { name: "System One" })).toBeTruthy();
    expect(screen.queryByRole("navigation")).toBeNull();
    expect(screen.queryByLabelText("Project name")).toBeNull();
  });

  it("opens an existing configured workspace without repeating setup", async () => {
    renderApp(createPreviewClient({ distillation: NOTHING }));
    expect(await screen.findByRole("heading", { name: /Your thoughts, expanded/ })).toBeTruthy();
    expect(screen.queryByRole("heading", { name: "System One" })).toBeNull();
  });

  it("configures the three graph roles before creating the first project", async () => {
    const client = { ...fresh(), kind: "desktop" as const };
    const save = vi.spyOn(client, "setCredential");
    renderApp(client);

    const firstKey = await screen.findByLabelText<HTMLInputElement>("Drex API key");
    expect(firstKey.type).toBe("password");
    fireEvent.change(firstKey, { target: { value: "test-drex-secret" } });
    fireEvent.click(screen.getByRole("button", { name: "Save and continue" }));
    expect(await screen.findByRole("heading", { name: "System Two" })).toBeTruthy();
    const secondKey = screen.getByLabelText("OpenAI API key");
    fireEvent.change(secondKey, { target: { value: SECRET } });
    fireEvent.click(screen.getByRole("button", { name: "Save key" }));
    await waitFor(() => expect(save).toHaveBeenCalledWith("openai", SECRET));
    fireEvent.click(await screen.findByRole("button", { name: "Continue" }));

    expect(await screen.findByRole("heading", { name: "Embeddings" })).toBeTruthy();
    fireEvent.change(await screen.findByLabelText("Embedding model"), { target: { value: "openai-small" } });
    fireEvent.click(screen.getByLabelText("I understand existing projects keep their embedding model"));
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Continue" }).disabled).toBe(true);
    fireEvent.click(screen.getByLabelText("Allow cloud embeddings for new projects on this device"));
    fireEvent.click(screen.getByRole("button", { name: "Continue" }));

    expect(await screen.findByRole("heading", { name: "First project" })).toBeTruthy();
    fireEvent.change(screen.getByLabelText("Project name"), { target: { value: "CG Test Lab" } });
    fireEvent.click(screen.getByRole("button", { name: "Create project" }));
    expect(await screen.findByRole("button", { name: "Project: CG Test Lab" })).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Project: CG Test Lab" }));
    expect(screen.queryByRole("button", { name: /^Inbox/ })).toBeNull();
    expect(document.body.textContent).not.toContain(SECRET);
    const project = await client.getActiveProject();
    expect(await client.getGraphEmbedding(project.id)).toMatchObject({
      cloudConsent: true, identity: { model: "text-embedding-3-small" },
    });
    expect((await client.getAiConfig()).setupCompleted).toBe(true);
    expect((await client.getSemanticRecallStatus()).enabled).toBe(false);
  });

  it("offers only speech recognition setup on a fresh mobile install", async () => {
    const client = mobileFresh();
    expect(await screen.findByRole("heading", { name: "Choose speech recognition" })).toBeTruthy();
    expect(screen.queryByRole("list", { name: "Setup progress" })).toBeNull();
    expect(screen.queryByLabelText("Drex API key")).toBeNull();
    expect((await client.getAiConfig()).setupCompleted).toBe(false);
  });

  it("clears a rejected credential without echoing it", async () => {
    const client = fresh();
    vi.spyOn(client, "setCredential").mockRejectedValue(new AiSetupError("invalidCredentialFormat", "That doesn’t look like a valid key."));
    renderApp(client);
    const input = await screen.findByLabelText<HTMLInputElement>("Drex API key");
    fireEvent.change(input, { target: { value: "not a key" } });
    fireEvent.click(screen.getByRole("button", { name: "Save and continue" }));
    expect((await screen.findByRole("alert")).textContent).toContain("doesn’t look like a valid key");
    expect(input.value).toBe("");
    expect(document.body.textContent).not.toContain("not a key");
  });
});

describe("Ask Arthur without a language-model connection", () => {
  it("explains the missing AI provider on the Ask page and offers Connect AI", async () => {
    phone.start();
    renderMobile(createPreviewClient({ distillation: NOTHING, ai: { credentials: [] } }));
    fireEvent.click(await screen.findByRole("button", { name: /^Ask about/ }));
    const page = await screen.findByRole("region", { name: "Ask Arthur" });
    expect(page.textContent).toContain("Ask Arthur can’t write answers until you connect AI");
    fireEvent.click(within(page).getByRole("button", { name: "Connect AI" }));
    expect(await screen.findByRole("heading", { name: "Voice recording" })).toBeTruthy();
  });

  it("shows nothing extra when AI is connected", async () => {
    phone.start();
    renderMobile(createPreviewClient({ distillation: NOTHING }));
    fireEvent.click(await screen.findByRole("button", { name: /^Ask about/ }));
    const page = await screen.findByRole("region", { name: "Ask Arthur" });
    expect(page.textContent).not.toContain("until you connect AI");
  });
});

describe("Settings → AI & Voice", () => {
  it("groups the interchangeable text providers separately from classification and voice", async () => {
    // The native Desktop client cannot record, so it has no speech row.
    const client = { ...createPreviewClient({ distillation: NOTHING }), capabilities: { voiceCapture: false, speechOutput: false } };
    renderApp(client, "settings");
    const section = (await screen.findByRole("heading", { name: "AI & Voice" })).closest("section")!;
    const systemTwo = within(await within(section).findByRole("region", { name: /System Two/ }));
    expect(systemTwo.getByText(/One key is enough/)).toBeTruthy();
    expect(within(systemTwo.getByRole("group", { name: "OpenAI" })).getByText("Active for text")).toBeTruthy();
    expect(within(systemTwo.getByRole("group", { name: "OpenCode Go" })).getByText("No key saved")).toBeTruthy();
    expect(within(within(section).getByRole("region", { name: /System One/ })).getByRole("group", { name: "Drex" })).toBeTruthy();
    const text = section.textContent ?? "";
    expect(text).toContain("gpt-4.1-mini");
    expect(text).toContain("Semantic Recall embeddings");
    expect(text).not.toMatch(/Voice Capture/);
  });

  it("separates 'OpenAI connected' from 'Semantic Recall Off' and never turns consent on", async () => {
    const client = createPreviewClient({ distillation: NOTHING });
    const enable = vi.spyOn(client, "setSemanticRecallEnabled");
    renderApp(client, "settings");
    expect(await screen.findByText(/OpenAI connected · Semantic Recall Off/)).toBeTruthy();
    expect(enable).not.toHaveBeenCalled();
  });

  it("tests a capability and reports each outcome in plain words", async () => {
    for (const [outcome, words] of [
      ["connected", "Connected."],
      ["invalidCredential", "Invalid credential."],
      ["unreachable", "Provider unreachable."],
      ["unavailable", "Capability unavailable."],
    ] as const) {
      const { unmount } = renderApp(createPreviewClient({ distillation: NOTHING, ai: { testOutcomes: { llm: outcome } } }), "settings");
      fireEvent.click(await screen.findByRole("button", { name: "Test Organizing and Ask Arthur" }));
      expect(await screen.findByText(words)).toBeTruthy();
      unmount();
    }
  });

  it("changes the key through a write-only form and clears it", async () => {
    const client = createPreviewClient({ distillation: NOTHING });
    const set = vi.spyOn(client, "setCredential");
    renderApp(client, "settings");
    fireEvent.click(await screen.findByRole("button", { name: "Change key" }));
    const input = screen.getByLabelText("OpenAI API key") as HTMLInputElement;
    expect(input.value).toBe("");
    fireEvent.change(input, { target: { value: SECRET } });
    fireEvent.click(screen.getByRole("button", { name: "Replace key" }));
    await waitFor(() => expect(set).toHaveBeenCalledWith("openai", SECRET));
    await waitFor(() => expect(screen.queryByLabelText("OpenAI API key")).toBeNull());
    expect(document.body.textContent).not.toContain(SECRET);
  });

  it("removes the credential only after confirming what stops working, leaves knowledge alone, and capabilities become unavailable", async () => {
    const client = createPreviewClient({ distillation: NOTHING });
    await client.createCapture({ source: "text", content: TEXT });
    renderApp(client, "settings");
    fireEvent.click(await screen.findByRole("button", { name: "Remove key" }));
    const confirm = screen.getByRole("group", { name: "Remove the OpenAI key" });
    expect(confirm.textContent).toContain("Your captures and ideas stay exactly as they are");
    expect(await client.hasCredential("openai")).toBe(true);
    fireEvent.click(within(confirm).getByRole("button", { name: "Remove key" }));
    expect(await within(screen.getByRole("group", { name: "OpenAI" })).findByText("No key saved")).toBeTruthy();
    expect(screen.getAllByText("Needs a key")).toHaveLength(3);
    expect(await client.hasCredential("openai")).toBe(false);
    expect(screen.getByText(/No OpenAI key · Semantic Recall Off/)).toBeTruthy();
    expect(screen.getByText(/Recall still finds ideas by the words you used/)).toBeTruthy();
    expect((await client.listCaptures()).length).toBe(1);
  });

  it("adds, replaces and removes the Drex key from Settings", async () => {
    const client = createPreviewClient({ distillation: NOTHING });
    const set = vi.spyOn(client, "setCredential");
    const remove = vi.spyOn(client, "deleteCredential");
    const testProvider = vi.spyOn(client, "testProvider");
    renderApp(client, "settings");

    const drex = within(await screen.findByRole("group", { name: "Drex" }));
    expect(drex.getByText("No Drex key")).toBeTruthy();
    fireEvent.click(drex.getByRole("button", { name: "Add key" }));
    fireEvent.change(drex.getByLabelText("Drex API key"), { target: { value: "drex-fixture-secret" } });
    fireEvent.click(drex.getByRole("button", { name: "Save key" }));
    await drex.findByText(/Drex key.*configured/);
    expect(set).toHaveBeenCalledWith("drex", "drex-fixture-secret");

    fireEvent.click(drex.getByRole("button", { name: "Change key" }));
    const input = drex.getByLabelText<HTMLInputElement>("Drex API key");
    expect(input.value).toBe("");
    fireEvent.change(input, { target: { value: "drex-replacement" } });
    fireEvent.click(drex.getByRole("button", { name: "Replace key" }));
    await drex.findByRole("button", { name: "Change key" });
    expect(set).toHaveBeenLastCalledWith("drex", "drex-replacement");

    fireEvent.click(drex.getByRole("button", { name: "Remove key" }));
    const confirmation = drex.getByRole("group", { name: "Remove the Drex key" });
    expect(confirmation.textContent).toContain("Cognitive Graph analysis");
    expect(await client.hasCredential("drex")).toBe(true);
    fireEvent.click(within(confirmation).getByRole("button", { name: "Remove key" }));
    await drex.findByText("No Drex key");
    expect(remove).toHaveBeenCalledWith("drex");
    expect(await client.hasCredential("openai")).toBe(true);
    expect(testProvider).not.toHaveBeenCalled();
  });

  it("requires Contributor consent before switching text generation to OpenCode Go", async () => {
    const client = createPreviewClient({ distillation: NOTHING, ai: { credentials: [] } });
    renderApp(client, "settings");
    const provider = within(await screen.findByRole("group", { name: "OpenCode Go" }));
    fireEvent.click(provider.getByRole("button", { name: "Add key" }));
    fireEvent.change(provider.getByLabelText("OpenCode Go API key"), { target: { value: "go-fixture-secret" } });
    const save = provider.getByRole<HTMLButtonElement>("button", { name: "Save key" });
    expect(save.disabled).toBe(true);
    fireEvent.click(provider.getByRole("checkbox", { name: /Meta may use submitted text/ }));
    fireEvent.click(save);
    await provider.findByText("Active for text");
    expect(await client.hasCredential("openai")).toBe(false);
    const { capabilities } = await client.getAiConfig();
    expect(capabilities.find((entry) => entry.capability === "llm")?.provider).toBe("opencode");
    expect(capabilities.find((entry) => entry.capability === "embeddings")?.provider).toBe("openai");
  });

  it("switches between saved keys without entering either again", async () => {
    const client = createPreviewClient({ distillation: NOTHING, ai: { credentials: ["openai", "opencode"] } });
    const select = vi.spyOn(client, "selectLanguageProvider");
    const store = vi.spyOn(client, "setCredential");
    renderApp(client, "settings");
    const go = within(await screen.findByRole("group", { name: "OpenCode Go" }));
    fireEvent.click(go.getByRole("button", { name: "Use OpenCode Go" }));
    const disclosure = within(go.getByRole("group", { name: "OpenCode Go data use" }));
    expect(disclosure.getByText(/Meta may use/)).toBeTruthy();
    expect(select).not.toHaveBeenCalled();
    fireEvent.click(disclosure.getByRole("button", { name: "Use OpenCode Go" }));
    await go.findByText("Active for text");
    expect(select).toHaveBeenCalledWith("opencode", true);
    const openAi = within(screen.getByRole("group", { name: "OpenAI" }));
    fireEvent.click(openAi.getByRole("button", { name: "Use OpenAI" }));
    await openAi.findByText("Active for text");
    expect(select).toHaveBeenLastCalledWith("openai", undefined);
    expect(store).not.toHaveBeenCalled();
    expect(await client.hasCredential("opencode")).toBe(true);
  });

  it("provides all three modes and keeps the local model controls independent of keys", async () => {
    phone.start();
    const client = createPreviewClient({ distillation: NOTHING, ai: { credentials: [] } });
    vi.spyOn(client, "checkSystemRecognition").mockResolvedValue("unsupported_language");
    renderMobile(client);
    fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
    const selector = await screen.findByRole<HTMLSelectElement>("combobox", { name: "Speech recognition" });
    expect(Array.from(selector.options, (option) => option.value)).toEqual(["system", "local", "cloud"]);
    fireEvent.change(selector, { target: { value: "system" } });
    expect(await screen.findByText("System recognition does not support the app language on this device.")).toBeTruthy();
    fireEvent.change(selector, { target: { value: "local" } });
    fireEvent.click(await screen.findByRole("button", { name: "Download model" }));
    expect(await client.getVoiceRecognition()).toMatchObject({ mode: "local", modelState: "ready" });
    fireEvent.click(await screen.findByRole("button", { name: "Delete model" }));
    expect(await screen.findByRole("button", { name: "Download model" })).toBeTruthy();
    expect(await client.getVoiceRecognition()).toMatchObject({ mode: "local", modelState: "missing" });
  });

  it("retains provider controls in the narrow desktop preview, whatever the speech mode", async () => {
    phone.start();
    renderMobile(createPreviewClient({ distillation: NOTHING, ai: { credentials: [] } }));
    fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
    const section = await screen.findByRole("region", { name: "Voice recording" });
    const selector = await within(section).findByRole("combobox", { name: "Speech recognition" });
    const provider = await within(section).findByRole("group", { name: "OpenAI" });
    fireEvent.click(within(provider).getByRole("button", { name: "Add key" }));
    expect(within(provider).getByLabelText("OpenAI API key")).toBeTruthy();
    expect(within(section).getByRole("group", { name: "Drex" })).toBeTruthy();
    expect(within(section).getByRole("group", { name: "OpenCode Go" })).toBeTruthy();

    fireEvent.change(selector, { target: { value: "local" } });
    expect(await within(section).findByRole("button", { name: "Download model" })).toBeTruthy();
    expect(within(section).getByRole("group", { name: "OpenAI" })).toBeTruthy();
  });
});
