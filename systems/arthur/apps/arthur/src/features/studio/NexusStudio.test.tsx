import { fireEvent, screen, within } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import type { ArthurClient, NexusSnapshot, NexusStudioState } from "../../client/arthur-client";
import { createPreviewClient } from "../../client/preview-client";
import { renderApp } from "../../test/render";

const config = { nodePath: "/node", cliPath: "/nexus-cli.cjs", projectsRoot: "/Projects", workspace: "", promptPath: "" };
const latestExport = "/Downloads/bean-shop-master.md";
const run: NonNullable<NexusStudioState["run"]> = {
  id: "run", mode: "nova", featureId: "ft_aaaaaaaaaaaa", submittedAt: "2026-12-03T12:00:00Z",
  config: { ...config, workspace: "/Work/bean-shop", promptPath: latestExport },
  snapshot: null, error: null, rejected: false,
};
const view = (change: Partial<NexusSnapshot>): NexusStudioState => ({
  defaults: config, latestExport,
  run: { ...run, snapshot: {
    phase: "running", driverActive: true, reason: null, completion: null,
    qa: { state: "none", agents: [], repairs: 0 }, findings: [], gate: null, activity: [], ...change,
  } },
});

async function open(nexus: NonNullable<ArthurClient["nexusStudio"]>) {
  const client = createPreviewClient();
  const project = await client.createProject("Bean Shop");
  await client.setActiveProject(project.id);
  renderApp({ ...client, nexusStudio: nexus }, "studio");
  return project;
}

it("follows a Nova feature through Sentry and finalizes it", async () => {
  const nexus = vi.fn<NonNullable<ArthurClient["nexusStudio"]>>()
    .mockResolvedValueOnce({ defaults: config, latestExport, run: null })
    .mockResolvedValueOnce(view({}))
    .mockResolvedValueOnce(view({ qa: { state: "running", agents: ["opencode", "glm"], repairs: 0 },
      activity: [{ id: "1", at: "2026-12-03T12:01:00Z", lane: "sentry", title: "Sentry QA run started", severity: "info" }] }))
    .mockResolvedValueOnce(view({ phase: "task-accepted", driverActive: false, qa: { state: "passed", agents: ["opencode"], repairs: 0 } }))
    .mockResolvedValue(view({ phase: "accepted", driverActive: false, qa: { state: "passed", agents: ["opencode"], repairs: 0 } }));
  const project = await open(nexus);

  expect(await screen.findByText("Nexus Nova")).toBeTruthy();
  const prompt = await screen.findByLabelText<HTMLInputElement>("Master Markdown");
  fireEvent.change(screen.getByLabelText("Projects folder"), { target: { value: "/Work" } });
  expect(prompt.value).toBe(latestExport);
  fireEvent.click(screen.getByRole("button", { name: "Send to Nexus" }));
  expect(nexus).toHaveBeenCalledWith(project.id, { kind: "submit", config: { ...config, projectsRoot: "/Work", promptPath: latestExport } });

  expect(await screen.findByText("Sentry is checking the workspace")).toBeTruthy();
  const stages = screen.getByRole("list", { name: "Run stages" });
  expect(within(stages).getAllByText("Assigned")).toHaveLength(2);
  expect(screen.getByText("Sentry started checking")).toBeTruthy();

  fireEvent.click(screen.getByRole("button", { name: "Refresh status" }));
  fireEvent.click(await screen.findByRole("button", { name: "Finalize feature" }));
  expect(nexus).toHaveBeenLastCalledWith(project.id, { kind: "finalize" });
  expect(await screen.findByText("Ready to deliver")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Finalize feature" })).toBeNull();
});

it("shows what a held feature waits for and can resume it", async () => {
  const nexus = vi.fn<NonNullable<ArthurClient["nexusStudio"]>>()
    .mockResolvedValueOnce(view({ phase: "waiting-operator", driverActive: false,
      gate: { gateId: "gate_1", expired: false, escalations: 0, findings: [{ title: "Orders can be read without signing in", severity: "high" }] } }))
    .mockResolvedValue(view({ phase: "blocked", driverActive: false, reason: { code: "EVIDENCE_NOT_USABLE", message: "No usable evidence." } }));
  const project = await open(nexus);

  expect(await screen.findByText("Orders can be read without signing in")).toBeTruthy();
  expect(screen.getByText("Decide these in the Nexus app, then refresh.")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Refresh status" }));
  expect(await screen.findByText("No usable evidence.")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Resume" }));
  expect(nexus).toHaveBeenLastCalledWith(project.id, { kind: "resume" });
});
