import { fireEvent, screen, within } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import type { NexusStudioState } from "../../client/arthur-client";
import { createPreviewClient } from "../../client/preview-client";
import { renderApp } from "../../test/render";

it("follows Nexus through Sentry QA and only labels a completed result final", async () => {
  const client = createPreviewClient();
  const project = await client.createProject("Bean Shop");
  await client.setActiveProject(project.id);
  const config = { nodePath: "/node", cliPath: "/nexus-cli.cjs", projectsRoot: "/Projects", workspace: "", promptPath: "" };
  const latestExport = "/Downloads/bean-shop-master.md";
  const run: NonNullable<NexusStudioState["run"]> = {
    id: "run", taskId: "task", sessionId: "session", workspaceId: "workspace",
    mode: "engineering-v2", submittedAt: "2026-11-12T12:00:00Z",
    config: { ...config, workspace: "/Work/bean-shop", promptPath: latestExport },
    snapshot: null, error: null, rejected: false,
  };
  const nexus = vi.fn<NonNullable<typeof client.nexusStudio>>()
    .mockResolvedValueOnce({ defaults: config, latestExport, run: null })
    .mockResolvedValueOnce({ defaults: config, latestExport, run: { ...run, snapshot: { status: "running", revision: "1" } } })
    .mockResolvedValueOnce({ defaults: config, latestExport, run: { ...run, snapshot: {
      status: "verifying", statusReason: "sentry-qa-running", revision: "2",
      sentryQa: { status: "running", agentIds: ["opencode", "deepseek", "glm", "chatgpt"], agentProgress: { active: 4, completed: 0 } }, reply: { text: "Draft output" },
    } } })
    .mockResolvedValueOnce({ defaults: config, latestExport, run: { ...run, snapshot: {
      status: "running", statusReason: "sentry-repair-running", revision: "3",
      sentryQa: { status: "repairing", findings: 3, repairAttempts: 1 },
    } } })
    .mockResolvedValue({ defaults: config, latestExport, run: { ...run, snapshot: {
      status: "completed", revision: "4", sentryQa: { status: "completed", findings: 0 }, reply: { text: "Completed output" },
    } } });
  renderApp({ ...client, nexusStudio: nexus }, "studio");

  const prompt = await screen.findByLabelText<HTMLInputElement>("Master Markdown");
  expect(prompt.value).toBe(latestExport);
  fireEvent.change(screen.getByLabelText("Projects folder"), { target: { value: "/Work" } });
  fireEvent.click(screen.getByRole("button", { name: "Send to Nexus" }));
  expect(nexus).toHaveBeenCalledWith(project.id, {
    kind: "submit", config: { ...config, projectsRoot: "/Work", promptPath: latestExport },
  });
  expect(await screen.findByText("Sentry is checking the workspace")).toBeTruthy();
  const stages = screen.getByRole("list", { name: "Run stages" });
  const agents = within(stages).getByRole("group", { name: "Sentry agents" });
  expect(within(agents).getAllByText("Assigned")).toHaveLength(4);
  expect(agents.getAttribute("data-split")).toBe("true");
  expect(within(stages).getByText("4 active · 0 finished")).toBeTruthy();
  expect(screen.getByRole("heading", { name: "Latest Nexus reply" })).toBeTruthy();
  expect(screen.queryByRole("heading", { name: "Final result" })).toBeNull();

  fireEvent.click(screen.getByRole("button", { name: "Refresh status" }));
  expect(await screen.findByText("Repair in progress")).toBeTruthy();
  const workflow = screen.getByRole("region", { name: "Project workflow" });
  expect(workflow.getAttribute("data-repairing")).toBe("true");
  fireEvent.click(screen.getByRole("button", { name: "Refresh status" }));
  const result = await screen.findByRole("region", { name: "Nexus result" });
  expect(within(result).getByRole("heading", { name: "Final result" })).toBeTruthy();
  expect(within(result).getByText("Completed output")).toBeTruthy();
  expect(agents.getAttribute("data-split")).toBe("false");
});
