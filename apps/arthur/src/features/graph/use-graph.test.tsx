import { act, renderHook, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { createPreviewClient } from "../../client/preview-client";
import { deferred } from "../../test/render";
import { useGraph } from "./use-graph";
import { cognitiveGraph, type Processing } from "../../client/cognitive-graph";

const scope = vi.hoisted(() => ({ activeProjectId: "first", dataVersion: 0 }));
const knowledge = vi.hoisted(() => ({ objects: [] as unknown[] }));
vi.mock("../knowledge/knowledge-context", () => ({ useKnowledge: () => knowledge }));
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


it("rereads native processing after source revisions refresh the knowledge collection", async () => {
  const available = vi.spyOn(cognitiveGraph, "available").mockReturnValue(true);
  const progress = { events: 1, dirty_sources: 0, incomplete_sources: 1,
    sources_without_complete_claims: 0, can_resume: false, jobs: {}, recent: [] };
  const initial: Processing = { enrolled: true, running: false, phase: "paused", error: null,
    openaiConfigured: true, drexConfigured: true, embeddingReady: true,
    maxBatchMicrousd: 960000, reservationStepMicrousd: 120000, remainingMicrousd: 4000000, progress };
  const processing = vi.spyOn(cognitiveGraph, "processing").mockResolvedValue(initial);
  context.client = { ...createPreviewClient(), kind: "desktop", getGraphEmbedding: async () => ({}) };
  scope.activeProjectId = "first";
  try {
    const { result, rerender } = renderHook(() => useGraph());
    await waitFor(() => expect(result.current.processing?.progress?.dirty_sources).toBe(0));
    processing.mockResolvedValue({ ...initial, progress: { ...progress, dirty_sources: 1, can_resume: true } });
    knowledge.objects = [];
    rerender();
    await waitFor(() => expect(result.current.processing?.progress?.dirty_sources).toBe(1));
    expect(result.current.processing?.progress?.can_resume).toBe(true);
  } finally { processing.mockRestore(); available.mockRestore(); }
});

it("authorizes the scoped Muse run without a total cap and preserves real GUI disclosure", async () => {
  const available = vi.spyOn(cognitiveGraph, "available").mockReturnValue(true);
  const state: Processing = { enrolled:false,running:false,phase:null,error:null,
    openaiConfigured:true,drexConfigured:true,embeddingReady:true,languageProvider:"opencode",
    languageProviderConfigured:true,budgetUnlimited:true,maxBatchMicrousd:960000,
    reservationStepMicrousd:120000,remainingMicrousd:0,progress:null };
  const processing = vi.spyOn(cognitiveGraph,"processing").mockResolvedValue(state);
  const page = vi.spyOn(cognitiveGraph,"page").mockResolvedValue({nodes:[],relations:[],nextNode:null,nextRelation:null});
  const start = vi.spyOn(cognitiveGraph,"start").mockResolvedValue();
  context.client = { ...createPreviewClient(),kind:"desktop",getGraphEmbedding:async()=>({}),
    getProjectGraph:async()=>({projectId:"muse",objects:[],relations:[],externalObjects:[]}) };
  scope.activeProjectId="muse";
  try {
    const { result }=renderHook(()=>useGraph());
    await waitFor(()=>expect(result.current.status).toBe("ready"));
    let running!: Promise<void>;
    act(()=>{running=result.current.infer();});
    await waitFor(()=>expect(result.current.consent?.message).toContain("no total monetary ceiling"));
    expect(result.current.consent?.message).toContain("Muse Spark 1.3 Contributor");
    expect(result.current.consent?.message).not.toContain("Luna");
    await act(async()=>{result.current.consent?.answer(true);await running;});
    expect(start).toHaveBeenCalledWith("muse",true,0,"opencode");
  } finally { available.mockRestore();processing.mockRestore();page.mockRestore();start.mockRestore(); }
});
