import { render, screen, within } from "@testing-library/react";
import { expect, it } from "vitest";
import { explainReason, NexusActivity, story } from "./NexusActivity";

const events = [
  "Controller accepted the task and owns its lifecycle", "Strategy selected: complex", "Orchestrator plan: 8 ordered step(s)",
  "Worker started", "shell-command failed", "Command run by agent engineer-1 (95 characters)", "Worker succeeded",
  "Check started: project", "Check pass: project", "Check fail: independent-review", "Verification verdict: failed",
  "Controller state: verifying → repair_pending", "Worker started", "Worker failed", "Controller refused (SESSION_FAILED)",
].map((title, index) => ({ id: String(index), at: "2026-12-03T15:30:00Z", lane: "nexus", title, severity: "info" }));

it("tells the run as attempts in plain words, without the tool noise", () => {
  const attempts = story(events);
  expect(attempts).toHaveLength(2);
  expect(attempts[0]!.map((step) => step.text)).toEqual([
    "Nexus accepted the task", "Planned the work in 8 steps", "Started building", "Finished building",
    "Project check passed", "Independent review did not pass",
  ]);
  expect(attempts[1]!.map((step) => [step.text, step.tone])).toEqual([
    ["Sent back for repairs", "neutral"], ["Started building", "neutral"], ["Building stopped with an error", "error"], ["Nexus stopped the run", "error"],
  ]);
});

it("keeps the original log one click away", () => {
  render(<NexusActivity activity={events} />);
  const region = screen.getByRole("region", { name: "What happened" });
  expect(within(region).getByRole("heading", { name: "First attempt" })).toBeTruthy();
  expect(within(region).getByRole("heading", { name: "Repair 1" })).toBeTruthy();
  expect(within(region).getByText("Technical log")).toBeTruthy();
  expect(within(region).getByText("Check pass: project")).toBeTruthy();
});

it("says which Nexus limit ran out", () => {
  expect(explainReason({ code: "SESSION_FAILED", message: "ADMISSION_REFUSED: budget-exhausted:uncachedInputTokens-exhausted." }))
    .toBe("Nexus stopped because the task used up its limit of new input tokens. Raise the limit in Nexus, then send the task again.");
  expect(explainReason({ code: "ORCHESTRATOR_REFUSED", message: "(opencode-go/glm-5.3: budget-exhausted, requests-exhausted)" }))
    .toContain("model requests");
  expect(explainReason({ code: "EVIDENCE_NOT_USABLE", message: "x" })).toContain("Sentry");
  expect(explainReason({ code: "SOMETHING_ELSE", message: "Raw words." })).toBeNull();
});
