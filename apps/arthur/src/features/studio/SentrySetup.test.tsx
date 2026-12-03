import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import type { ArthurClient, SentryState } from "../../client/arthur-client";
import { createPreviewClient } from "../../client/preview-client";
import { renderApp } from "../../test/render";

const KEY = "synthetic-key-0123456789";
const running: SentryState = {
  installed: true,
  running: true,
  keys: [
    { name: "OPENAI_API_KEY", label: "OpenAI", configured: false, unreadable: false },
    { name: "OPENCODE_API_KEY", label: "OpenCode", configured: true, unreadable: false },
  ],
  agents: [{ id: "glm", label: "GLM", model: "glm-5.3-flash", effort: "low", levels: ["low", "max"] }],
};

async function open(sentry: NonNullable<ArthurClient["sentrySetup"]>) {
  const client = createPreviewClient();
  const project = await client.createProject("Bean Shop");
  await client.setActiveProject(project.id);
  const config = { nodePath: "/node", cliPath: "/cli.cjs", projectsRoot: "/Projects", workspace: "", promptPath: "" };
  renderApp({ ...client, nexusStudio: async () => ({ defaults: config, latestExport: null, run: null }), sentrySetup: sentry }, "studio");
  const nav = await screen.findByRole("navigation", { name: "Arthur Trinity" });
  fireEvent.click(within(nav).getByRole("button", { name: "Sentry models" }));
  expect(await screen.findByRole("heading", { name: "Sentry models", level: 1 })).toBeTruthy();
  expect(screen.queryByRole("list", { name: "Run stages" })).toBeNull();
}

it("saves a key and never keeps it on screen", async () => {
  const sentry = vi.fn<NonNullable<ArthurClient["sentrySetup"]>>().mockResolvedValue(running);
  await open(sentry);
  const row = await screen.findByRole("group", { name: "OpenAI" });
  const input = within(row).getByLabelText<HTMLInputElement>("Key");
  expect(input.type).toBe("password");
  fireEvent.change(input, { target: { value: KEY } });
  fireEvent.click(within(row).getByRole("button", { name: "Save key" }));
  expect(sentry).toHaveBeenLastCalledWith({ kind: "setKey", name: "OPENAI_API_KEY", value: KEY });
  await waitFor(() => expect(input.value).toBe(""));
});

it("removes a key only after confirmation, and changes a model and its reasoning", async () => {
  const sentry = vi.fn<NonNullable<ArthurClient["sentrySetup"]>>().mockResolvedValue(running);
  await open(sentry);
  const row = await screen.findByRole("group", { name: "OpenCode" });
  expect(within(row).getByText("Saved in Sentry")).toBeTruthy();
  fireEvent.click(within(row).getByRole("button", { name: "Remove key" }));
  expect(sentry).toHaveBeenCalledTimes(1);
  fireEvent.click(within(row).getByRole("button", { name: "Confirm removal" }));
  expect(sentry).toHaveBeenLastCalledWith({ kind: "clearKey", name: "OPENCODE_API_KEY" });

  const agent = screen.getByRole("group", { name: "GLM" });
  const model = within(agent).getByLabelText<HTMLInputElement>("Model");
  await waitFor(() => expect(model.matches(":disabled")).toBe(false));
  expect(model.value).toBe("glm-5.3-flash");
  fireEvent.change(model, { target: { value: "glm-6" } });
  fireEvent.click(within(agent).getByRole("button", { name: "Save model" }));
  expect(sentry).toHaveBeenLastCalledWith({ kind: "setModel", agent: "glm", model: "glm-6" });
  const effort = within(agent).getByLabelText<HTMLSelectElement>("Reasoning");
  await waitFor(() => expect(effort.matches(":disabled")).toBe(false));
  fireEvent.change(effort, { target: { value: "max" } });
  expect(sentry).toHaveBeenLastCalledWith({ kind: "setEffort", agent: "glm", level: "max" });
});

it("offers to open a closed Sentry and shows a failure", async () => {
  const sentry = vi.fn<NonNullable<ArthurClient["sentrySetup"]>>()
    .mockResolvedValueOnce({ installed: true, running: false, keys: [], agents: [] })
    .mockRejectedValueOnce(new Error("Sentry couldn't be opened."))
    .mockResolvedValue(running);
  await open(sentry);
  fireEvent.click(await screen.findByRole("button", { name: "Open Sentry" }));
  expect(await screen.findByText("Sentry couldn't be opened.")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Check again" }));
  expect(await screen.findByRole("group", { name: "OpenAI" })).toBeTruthy();
});

it("is its own page in the Trinity sidebar, not part of the project run", async () => {
  const sentry = vi.fn<NonNullable<ArthurClient["sentrySetup"]>>().mockResolvedValue(running);
  await open(sentry);
  const nav = screen.getByRole("navigation", { name: "Arthur Trinity" });
  fireEvent.click(within(nav).getByRole("button", { name: "Project run" }));
  expect(await screen.findByRole("list", { name: "Run stages" })).toBeTruthy();
  expect(screen.queryByRole("heading", { name: "Sentry models" })).toBeNull();
});
