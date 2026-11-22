import { act, renderHook, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { createPreviewClient } from "../../client/preview-client";
import { deferred } from "../../test/render";
import { useGraph } from "./use-graph";

const scope = vi.hoisted(() => ({ activeProjectId: "first", dataVersion: 0 }));
const context = vi.hoisted(() => ({ client: undefined as unknown }));
vi.mock("../projects/projects-context", () => ({ useProjects: () => scope }));
vi.mock("../../hooks/use-arthur-client", () => ({ useArthurClient: () => context.client }));

it("ignores stale graph refresh results and errors after project switching", async () => {
  const base = createPreviewClient();
  const slow = deferred<Awaited<ReturnType<typeof base.getProjectGraph>>>();
  let delay = false;
  const old = { id: "old", sourceObjectId: "a", targetObjectId: "b", kind: "related_to" as const,
    origin: "user" as const, createdAt: "2026-11-22T00:00:00Z" };
  context.client = { ...base, getProjectGraph: vi.fn(async (project: string) => {
    if (project === "first" && delay) return slow.promise;
    return { projectId: project, objects: [], relations: project === "first" ? [old] : [], externalObjects: [] };
  }) };
  scope.activeProjectId = "first";
  const { result, rerender } = renderHook(() => useGraph());
  await waitFor(() => expect(result.current.relations).toEqual([old]));
  delay = true;
  let refresh!: Promise<void>;
  act(() => { refresh = result.current.refresh(); });
  scope.activeProjectId = "second";
  rerender();
  await waitFor(() => expect(result.current.status).toBe("ready"));
  expect(result.current.relations).toEqual([]);
  await act(async () => { slow.resolve({ projectId: "first", objects: [], relations: [old], externalObjects: [] }); await refresh; });
  expect(result.current.relations).toEqual([]);

  // A failed old-project refresh must not replace the new project's error state either.
  scope.activeProjectId = "first";
  delay = false;
  rerender();
  await waitFor(() => expect(result.current.relations).toEqual([old]));
  const failing = deferred<Awaited<ReturnType<typeof base.getProjectGraph>>>();
  context.client = { ...base, getProjectGraph: vi.fn(async (project: string) =>
    project === "first" ? failing.promise : { projectId: project, objects: [], relations: [], externalObjects: [] }) };
  rerender();
  act(() => { refresh = result.current.refresh(); });
  scope.activeProjectId = "second";
  rerender();
  await waitFor(() => expect(result.current.relations).toEqual([]));
  await act(async () => { failing.reject(new Error("old project unavailable")); await refresh; });
  expect(result.current.error).toBeNull();
});
