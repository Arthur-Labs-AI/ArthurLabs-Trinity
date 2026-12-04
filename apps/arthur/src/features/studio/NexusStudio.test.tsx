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

it("says when Nexus accepted a build with findings it did not fix", async () => {
  const left = [{ title: "Fractional quantity is not saved", severity: "low" }];
  await open(vi.fn<NonNullable<ArthurClient["nexusStudio"]>>().mockResolvedValue(view({
    phase: "accepted", driverActive: false, acceptance: "accepted-with-residual-findings",
    findings: left, residualFindings: left,
  })));

  const section = await screen.findByRole("region", { name: "Known findings left open" });
  expect(within(section).getByText("Fractional quantity is not saved")).toBeTruthy();
  expect(screen.getAllByText("Done, with 1 known finding")).toHaveLength(2);
  expect(screen.queryByText("Verified delivery")).toBeNull();
});

it("says that finalizing already ran and left the feature open", async () => {
  await open(vi.fn<NonNullable<ArthurClient["nexusStudio"]>>().mockResolvedValue(view({
    phase: "task-accepted", driverActive: false, finalizations: 1,
  })));

  expect(await screen.findByText(/Finalizing already ran/)).toBeTruthy();
  expect(screen.getByText("Built, but not fully verified")).toBeTruthy();
  expect(screen.getByText("Not fully verified")).toBeTruthy();
  expect(screen.queryByText("Waiting to be finalized")).toBeNull();
  expect(screen.getByRole("button", { name: "Finalize feature" })).toBeTruthy();
});

const atLimit = (severity: string) => view({
  phase: "waiting-operator", driverActive: false,
  completion: { eligible: false, counts: { required: 12, verified: 12 } },
  gate: { gateId: "gate_2", expired: false, escalations: 1, codes: ["cycle-limit"], findings: [] },
  findings: [
    { title: "Fixed one", severity: "medium", state: "resolved-by-retest" },
    { title: "Stored order crashes the page", severity, state: "outstanding" },
  ],
});

it("shows a verified build that ran out of repairs as ready and can start a fixing run", async () => {
  const nexus = vi.fn<NonNullable<ArthurClient["nexusStudio"]>>().mockResolvedValue(atLimit("medium"));
  const project = await open(nexus);

  const section = await screen.findByRole("region", { name: "Open findings" });
  expect(within(section).getByText("Stored order crashes the page")).toBeTruthy();
  expect(within(section).queryByText("Fixed one")).toBeNull();
  expect(screen.getAllByText("Ready, with 1 open finding")).toHaveLength(2);
  expect(screen.queryByText("Waiting for your decision")).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Fix in a new run" }));
  expect(nexus).toHaveBeenLastCalledWith(project.id, { kind: "repair" });
});

it("does not call a build with a high finding ready", async () => {
  await open(vi.fn<NonNullable<ArthurClient["nexusStudio"]>>().mockResolvedValue(atLimit("high")));

  expect(await screen.findByText("Waiting for your decision")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Fix in a new run" })).toBeNull();
});

const finished = (severity: string) => view({
  phase: "finished-open", driverActive: false,
  finished: { planVerified: true, cause: "SENTRY_REPAIR_LIMITS" },
  findings: [{ title: "Stored order crashes the page", severity, state: "outstanding" }],
});

it("shows a feature Nexus finished with minor findings as ready, with a fixing run", async () => {
  const nexus = vi.fn<NonNullable<ArthurClient["nexusStudio"]>>().mockResolvedValue(finished("medium"));
  const project = await open(nexus);

  const section = await screen.findByRole("region", { name: "Open findings" });
  expect(within(section).getByText(/finished the feature without accepting it: these/)).toBeTruthy();
  expect(screen.getAllByText("Ready, with 1 open finding")).toHaveLength(2);
  fireEvent.click(screen.getByRole("button", { name: "Fix in a new run" }));
  expect(nexus).toHaveBeenLastCalledWith(project.id, { kind: "repair" });
});

it("offers a fixing run but does not say ready when a finished feature keeps a high finding", async () => {
  await open(vi.fn<NonNullable<ArthurClient["nexusStudio"]>>().mockResolvedValue(finished("high")));

  expect(await screen.findByText(/A high or unrated finding is still open/)).toBeTruthy();
  expect(screen.queryByText("Ready, with 1 open finding")).toBeNull();
  expect(screen.getAllByText("Finished with open issues").length).toBeGreaterThan(0);
  expect(screen.getByRole("button", { name: "Fix in a new run" })).toBeTruthy();
});
