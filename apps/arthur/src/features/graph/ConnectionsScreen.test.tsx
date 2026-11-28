import { INBOX_PROJECT_ID } from "@arthur/contracts";
import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { KnowledgeObject } from "@arthur/contracts";
import type { Cg25View, Processing, Relation } from "@arthur/contracts";
import { RelationError, type ArthurClient } from "../../client/arthur-client";
import { createPreviewClient, type PreviewClientOptions } from "../../client/preview-client";
import { deferred, renderApp } from "../../test/render";

const TEXT = "Capture should be faster. Email Ignatov about the demo. How should conflicts work? Notes on the graph.";
const FOUR: PreviewClientOptions["distillation"] = {
  candidates: () => [
    { kind: "idea", title: "Faster capture", body: "Capture should be faster.", evidence: "Capture should be faster" },
    { kind: "task", title: "Email Ignatov", body: "Email Ignatov about the demo.", evidence: "Email Ignatov about the demo" },
    { kind: "question", title: "Conflict handling", body: "How should conflicts work?", evidence: "How should conflicts work" },
    { kind: "note", title: "Graph notes", body: "Notes on the graph.", evidence: "Notes on the graph" },
  ],
};

async function graph(options: PreviewClientOptions = {}) {
  const client = createPreviewClient({ distillation: FOUR, ...options });
  const capture = await client.createCapture({ source: "text", content: TEXT });
  const objects = await client.distillCapture(capture.id);
  const by = (title: string) => (objects as KnowledgeObject[]).find((o) => o.title === title)!;
  return { client, objects, by };
}

const map = () => screen.getByRole("group", { name: "Knowledge map" });
const node = (title: string) => within(map()).getByRole("button", { name: `Node: ${title}` });
const edge = (text: string) => within(map()).getByRole("button", { name: `Edge: ${text}` });
const details = () => screen.getByRole("complementary", { name: "Connection details" });
const positions = () => [...map().querySelectorAll(".node")].map((n) => n.getAttribute("transform"));
const open = async (client: ArthurClient) => {
  renderApp(client, "connections");
  await screen.findByRole("group", { name: "Knowledge map" });
  // Ideas and relations load independently: the map can exist before its edges do, so wait for both.
  await waitFor(() => expect(screen.queryByText("Loading connections…")).toBeNull());
};

describe("ConnectionsScreen", () => {
  it("zooms the map around the pointer without changing the graph layout", async () => {
    const { client } = await graph();
    await open(client);
    const canvas = map() as unknown as SVGSVGElement;
    const before = canvas.getAttribute("viewBox")!.split(" ").map(Number);
    const originalPositions = positions();
    Object.defineProperty(canvas, "getScreenCTM", { configurable: true, value: () => ({ inverse: () => ({}) }) });
    Object.defineProperty(canvas, "createSVGPoint", { configurable: true, value: () => ({ x: 0, y: 0, matrixTransform() { return { x: 0, y: 0 }; } }) });
    fireEvent.wheel(canvas, { deltaY: -100, clientX: 20, clientY: 20 });
    const after = canvas.getAttribute("viewBox")!.split(" ").map(Number);
    expect(after[2]!).toBeLessThan(before[2]!);
    expect(positions()).toEqual(originalPositions);
    fireEvent.click(node("Faster capture"));
    expect(node("Faster capture").getAttribute("aria-pressed")).toBe("true");
  });

  it("shows review-only suggestions without claiming inference is incomplete", async () => {
    const { client } = await graph();
    const availability = vi.spyOn(client, "graphAnalysisAvailable").mockReturnValue(true);
    const processing = vi.spyOn(client, "getGraphProcessing").mockResolvedValue({
      enrolled: true, running: false, phase: "paused", error: null,
      embeddingProviderConfigured: true, credentialsMissing: false, drexConfigured: true, embeddingReady: true,
      maxBatchMicrousd: 960_000, reservationStepMicrousd: 120_000, remainingMicrousd: 4_728_468,
      progress: { events: 16, dirty_sources: 0, incomplete_sources: 2, review_only_sources: 2,
        sources_without_complete_claims: 0, can_resume: false, jobs: {}, recent: [] },
    });
    const read = vi.spyOn(client, "getGraphPage").mockResolvedValue({ nodes: [], relations: [], nextNode: null, nextRelation: null });
    const start = vi.spyOn(client, "startGraphAnalysis");
    try {
      await open({ ...client, kind: "desktop", getGraphEmbedding: async () => ({
        identity: { provider: "openai", model: "text-embedding-3-small", revision: null,
          dimensions: 1536, distanceMetric: "cosine", inputTemplate: "cg2.embedding.1",
          mode: "cloud", selectedAt: "2026-11-22T00:00:00Z" },
        cloudConsent: true, availability: "available", initialization: "pendingIndex",
      }) });
      expect(await screen.findByText("Analysis finished with suggestions awaiting review.")).toBeTruthy();
      expect(screen.getByText("2 awaiting review")).toBeTruthy();
      expect(screen.queryByText(/^[0-9]+ incomplete$/)).toBeNull();
      const connectAll = screen.getByRole<HTMLButtonElement>("button", { name: "Connect All" });
      fireEvent.click(connectAll);
      await waitFor(() => expect(connectAll.disabled).toBe(false));
      expect(screen.getByText("All current sources have been processed.")).toBeTruthy();
      expect(screen.queryByText("No work can be retried for these source revisions.")).toBeNull();
      expect(start).not.toHaveBeenCalled();
    } finally {
      availability.mockRestore(); processing.mockRestore(); read.mockRestore(); start.mockRestore();
    }
  });

  it("starts the native project queue once after confirming its total spending limit", async () => {
    const { client } = await graph();
    const legacy = vi.fn(client.inferRelations);
    const eligible: Awaited<ReturnType<ArthurClient["getGraphEmbedding"]>> = {
      identity: { provider: "openai", model: "text-embedding-3-large", revision: null,
        dimensions: 3072, distanceMetric: "cosine", inputTemplate: "cg2.embedding.1",
        mode: "cloud", selectedAt: "2026-11-22T00:00:00Z" },
      cloudConsent: true, availability: "available", initialization: "pendingIndex",
    };
    const ready: Processing = {
      enrolled: false, running: false, phase: null, error: null,
      embeddingProviderConfigured: true, credentialsMissing: false, drexConfigured: true, embeddingReady: true,
      maxBatchMicrousd: 960_000, reservationStepMicrousd: 120_000, remainingMicrousd: 4_728_468, progress: null,
    };
    const availability = vi.spyOn(client, "graphAnalysisAvailable").mockReturnValue(true);
    const processing = vi.spyOn(client, "getGraphProcessing").mockResolvedValue({ ...ready, embeddingReady: false });
    let embedding = { ...eligible, cloudConsent: false };
    const setGraphEmbeddingConsent = vi.fn(async () => {
      embedding = eligible;
      processing.mockResolvedValue(ready);
      return embedding;
    });
    const read = vi.spyOn(client, "getGraphPage").mockResolvedValue({ nodes: [], relations: [], nextNode: null, nextRelation: null });
    const start = vi.spyOn(client, "startGraphAnalysis").mockImplementation(async () => {
      processing.mockResolvedValue({ ...ready, enrolled: true, running: true, phase: "embedding",
        progress: { events: 10, dirty_sources: 2, incomplete_sources: 0, sources_without_complete_claims: 0, can_resume: true, jobs: {}, recent: [] } });
    });
    try {
      await open({ ...client, kind: "desktop", inferRelations: legacy, getGraphEmbedding: async () => embedding, setGraphEmbeddingConsent });
      const find = await screen.findByRole<HTMLButtonElement>("button", { name: "Connect All" });
      fireEvent.click(await screen.findByRole("button", { name: "Open Graph setup" }));
      fireEvent.click(await screen.findByRole("button", { name: "Allow cloud embeddings on this device" }));
      await waitFor(() => expect(screen.queryByRole("region", { name: "Graph setup" })).toBeNull());
      expect(setGraphEmbeddingConsent).toHaveBeenCalledWith(INBOX_PROJECT_ID, true);
      expect(start).not.toHaveBeenCalled();
      fireEvent.click(find);
      const consent = await screen.findByRole("group", { name: "Graph analysis consent" });
      expect(within(consent).getByText(/batches of up to USD 0\.96, with a total spending limit of USD 4\.728468/)).toBeTruthy();
      fireEvent.click(within(consent).getByRole("button", { name: "Cancel" }));
      await waitFor(() => expect(screen.getByRole<HTMLButtonElement>("button", { name: "Connect All" }).disabled).toBe(false));
      expect(start).not.toHaveBeenCalled();

      fireEvent.click(screen.getByRole("button", { name: "Connect All" }));
      fireEvent.click(await screen.findByRole("button", { name: "Run graph analysis" }));
      expect(await screen.findByText("Analyzing connections…")).toBeTruthy();
      expect(screen.getByText("2 queued")).toBeTruthy();
      expect(screen.queryByText("Generating claim embeddings…")).toBeNull();
      const details = screen.getByRole("button", { name: "Analysis details" });
      expect(details.getAttribute("aria-expanded")).toBe("false");
      fireEvent.click(details);
      expect(screen.getByText("Generating claim embeddings…")).toBeTruthy();
      fireEvent.click(details);
      expect(screen.queryByRole("group", { name: "Graph analysis consent" })).toBeNull();
      processing.mockResolvedValue({ ...ready, enrolled: true, phase: "paused",
        progress: { events: 15, dirty_sources: 0, incomplete_sources: 4, sources_without_complete_claims: 3, can_resume: false, jobs: {}, recent: [] },
        spend: { reportedAtConfiguredRatesMicrousd: 61980, unresolvedUsageMicrousd: 41784,
          outstandingReservationsMicrousd: 120000, priorUnsettledEnvelopesMicrousd: 20000, providerInvoiceMicrousd: null } });
      expect(await screen.findByText("Graph analysis ended with incomplete sources.")).toBeTruthy();
      expect(screen.getByText("4 incomplete")).toBeTruthy();
      expect(screen.queryByText("0 queued")).toBeNull();
      expect(screen.getByText("USD 0.06")).toBeTruthy();
      expect(screen.queryByText("Held for unconfirmed usage")).toBeNull();
      fireEvent.click(details);
      expect(screen.getByText("Claim extraction was incomplete for 3 of these sources.")).toBeTruthy();
      expect(screen.getByText("Held for unconfirmed usage")).toBeTruthy();
      expect(screen.getByText("USD 0.04")).toBeTruthy();
      expect(screen.getByText("Unsettled reservations")).toBeTruthy();
      expect(screen.getByText("USD 0.14")).toBeTruthy();
      const connectAll = screen.getByRole<HTMLButtonElement>("button", { name: "Connect All" });
      await waitFor(() => expect(connectAll.disabled).toBe(false));
      fireEvent.click(connectAll);
      await waitFor(() => expect(connectAll.disabled).toBe(false));
      expect(screen.getByText("No work can be retried for these source revisions.")).toBeTruthy();
      expect(screen.queryByRole("group", { name: "Graph analysis consent" })).toBeNull();
      expect(start.mock.calls).toEqual([[INBOX_PROJECT_ID, true, 4_728_468, undefined]]);
      expect(legacy).not.toHaveBeenCalled();
      expect(within(screen.getByRole("navigation", { name: "Primary" }))
        .queryByRole("button", { name: "Cognitive Graph" })).toBeNull();
    } finally {
      read.mockRestore();
      start.mockRestore();
      processing.mockRestore();
      availability.mockRestore();
    }
  });

  it("inspects Deferred proposals without adding them as graph links", async () => {
    const { client, by } = await graph();
    const a = by("Faster capture"); const b = by("Graph notes");
    const options = await client.listGraphEmbeddingOptions();
    const option = options.find((entry) => entry.provider === "openai")!;
    const embedding = await client.initializeInboxGraph({ optionId: option.id, confirmed: true, cloudConsent: true });
    const deferred: Relation = {
      id: "deferred-proof", version: 1, source: "claim-a", target: "claim-b", sourceObjectId: a.id, targetObjectId: b.id,
      createdAt: "2026-11-23T00:00:00Z", sourceStatement: a.body, targetStatement: b.body,
      sourceRevision: "rev-a", targetRevision: "rev-b", direction: "a_to_b", kind: "supports",
      status: "deferred", diagnostic: true, reason: "invalid_citation", evidence: [],
      classification: null, systemOne: null, verifier: "muse-spark-1.3-contributor", updatedAt: "2026-11-23T00:00:00Z",
    };
    const availability = vi.spyOn(client, "graphAnalysisAvailable").mockReturnValue(true);
    const read = vi.spyOn(client, "getGraphPage").mockResolvedValue({ nodes: [], relations: [deferred], nextNode: null, nextRelation: null });
    const history = vi.spyOn(client, "getRelationHistory").mockResolvedValue([]);
    try {
      await open({ ...client, kind: "desktop", getGraphEmbedding: async () => embedding });
      await waitFor(() => expect(read).toHaveBeenCalled());
      expect(within(map()).queryByRole("button", { name: /supports/ })).toBeNull();
      fireEvent.click(screen.getByRole("button", { name: "List" }));
      fireEvent.click(await screen.findByText("Deferred proposals", { exact: false }));
      fireEvent.click(screen.getByRole("button", { name: /Deferred:.*supports/ }));
      expect(within(details()).getByText("Deferred", { exact: true })).toBeTruthy();
      expect(within(details()).getByText("The verifier selected an invalid source citation. No evidence support was accepted.")).toBeTruthy();
      expect(within(details()).queryByText("Native evidence supported")).toBeNull();
    } finally { availability.mockRestore(); read.mockRestore(); history.mockRestore(); }
  });

  it.each([
    { reason: "grounded", diagnostics: ["historical_policy_requires_proposition_review"], message: "Historical evidence supported this proposal. Current proposition checks require review; the historical assessment is preserved." },
    { reason: "grounded", diagnostics: undefined, message: "The evidence review supported this proposal. It remains a diagnostic suggestion." },
    { reason: "semantic_interpretation_mismatch", message: "The evidence review disagreed with this proposed relationship. Review the source evidence before using it." },
    { reason: "ambiguous_primary", message: "The evidence review could not establish one clear relationship. Review the source evidence." },
  ])("shows the native $reason review outcome and isolates Suggested links to Connections", async ({ reason, message, diagnostics }) => {
    const { client, by } = await graph();
    const a = by("Faster capture");
    const b = by("Graph notes");
    await client.createRelation({ kind: "related_to", sourceObjectId: a.id, targetObjectId: b.id });
    const suggested: Relation = {
      verificationDiagnostics: diagnostics,
      id: "native-relation", version: 2, source: "claim-a", target: "claim-b",
      sourceObjectId: a.id, targetObjectId: b.id, createdAt: "2026-11-22T00:00:00Z",
      sourceStatement: a.body, targetStatement: b.body, direction: "a_to_b",
      kind: "supports", status: "suggested", diagnostic: true, reason,
      sourceRevision: "source-revision", targetRevision: "target-revision",
      classification: null, systemOne: null, verifier: "gpt-6-luna", updatedAt: "2026-11-22T00:00:00Z",
      evidence: [{ claim: "claim-a", role: "assertion", span: { field: "body", start_utf8: 0, end_utf8: 25, quote: a.body } }],
    };
    const options = await client.listGraphEmbeddingOptions();
    const option = options.find((entry) => entry.provider === "openai")!;
    const embedding = await client.initializeInboxGraph({ optionId: option.id, confirmed: true, cloudConsent: true });
    const availability = vi.spyOn(client, "graphAnalysisAvailable").mockReturnValue(true);
    const read = vi.spyOn(client, "getGraphPage").mockResolvedValue({ nodes: [], relations: [suggested], nextNode: null, nextRelation: null });
    const history = vi.spyOn(client, "getRelationHistory").mockResolvedValue([]);
    try {
      await open({ ...client, kind: "desktop", getGraphEmbedding: async () => embedding });
      fireEvent.click(await within(map()).findByRole("button", { name: /supports.*Suggested/ }));
      expect(within(details()).getByText("Source evidence")).toBeTruthy();
      expect(within(details()).getByText(message)).toBeTruthy();
      expect(within(details()).getByText("source-revision")).toBeTruthy();
      expect(history).toHaveBeenCalledWith(INBOX_PROJECT_ID, "native-relation", 2);
      expect(map().querySelector("[data-verification=suggested] path[stroke-dasharray]")).toBeTruthy();

      const filter = within(screen.getByRole("group", { name: "Verification status" }));
      fireEvent.click(filter.getByRole("button", { name: "Verified" }));
      expect(within(map()).queryByRole("button", { name: /supports/ })).toBeNull();
      fireEvent.click(screen.getByRole("button", { name: "List" }));
      expect(screen.getByText("No connections match this filter.")).toBeTruthy();
      expect(screen.queryByText("No connections yet. Use “Find connections”, or select an idea and add one yourself.")).toBeNull();
      fireEvent.click(screen.getByRole("button", { name: "Map" }));
      fireEvent.click(filter.getByRole("button", { name: "Suggested" }));
      expect(within(map()).getByRole("button", { name: /supports.*Suggested/ })).toBeTruthy();
      expect(within(map()).queryByRole("button", { name: /related to/ })).toBeNull();
      fireEvent.click(filter.getByRole("button", { name: "All" }));
      expect(within(map()).getByRole("button", { name: /related to/ })).toBeTruthy();
      expect((await client.getProjectGraph(INBOX_PROJECT_ID)).relations.map(({ kind }) => kind)).toEqual(["related_to"]);
    } finally {
      history.mockRestore();
      read.mockRestore();
      availability.mockRestore();
    }
  });

  it("renders CGv2.5 tiers, evidence, agreement and revisions, and Confirmed only by the user", async () => {
    const { client, by } = await graph();
    const a = by("Faster capture"); const b = by("Graph notes"); const c = by("Conflict handling");
    const options = await client.listGraphEmbeddingOptions();
    const option = options.find((entry) => entry.provider === "openai")!;
    const embedding = await client.initializeInboxGraph({ optionId: option.id, confirmed: true, cloudConsent: true });
    const view: Cg25View = {
      version: "cg25.tiers.1",
      kinds: ["duplicates", "extends", "depends_on", "contradicts", "derived_from", "supersedes", "supports"],
      tiers: ["related", "possible", "agreed", "confirmed"],
      related: [{ a: b.id, b: c.id, similarity: 0.61 }],
      relations: [{
        id: "rel-1", kind: "contradicts", direction: "symmetric", tier: "possible", version: 1,
        source: { object: a.id, revision: "rev-a1", title: a.title, quotes: ["Capture should be faster"] },
        target: { object: b.id, revision: "rev-b1", title: b.title, quotes: ["Notes on the graph"] },
        agreement: { version: "cg25.tiers.1", drex_agrees: false, drex_disagrees: ["no_relation"], drex_silent: false,
          verifier: null, high_impact: true, held_by: "drex_disagrees" },
        competing: { kind: "no_relation", why: "different actions" }, uncertainty: "medium",
      }],
    };
    const availability = vi.spyOn(client, "graphAnalysisAvailable").mockReturnValue(true);
    const read = vi.spyOn(client, "getGraphPage").mockResolvedValue({ nodes: [], relations: [], nextNode: null, nextRelation: null });
    const tiered = vi.spyOn(client, "getTieredGraph").mockResolvedValue(view);
    const decide = vi.spyOn(client, "decideTieredRelation").mockResolvedValue("confirmed");
    try {
      await open({ ...client, kind: "desktop", getGraphEmbedding: async () => embedding });
      const filter = within(await screen.findByRole("group", { name: "Relationship confidence" }));
      expect(filter.getByRole("button", { name: /Possible 1/ })).toBeTruthy();
      expect(filter.getByRole("button", { name: /Related 1/ })).toBeTruthy();
      // Possible is dashed; Related is faint; both are named with their tier.
      expect(map().querySelector("[data-tier=possible] path[stroke-dasharray]")).toBeTruthy();
      expect(map().querySelector("[data-tier=related] path[opacity='0.35']")).toBeTruthy();
      fireEvent.click(within(map()).getByRole("button", { name: /contradicts.*Possible/ }));
      expect(within(details()).getByText("Capture should be faster")).toBeTruthy();
      expect(within(details()).getByText("Notes on the graph")).toBeTruthy();
      expect(within(details()).getByText("Drex System One labelled the cited propositions differently.")).toBeTruthy();
      expect(within(details()).getByText("rev-a1")).toBeTruthy();
      expect(within(details()).getByText(/↔/)).toBeTruthy();
      fireEvent.click(within(details()).getByRole("button", { name: "Confirm relationship" }));
      await waitFor(() => expect(decide).toHaveBeenCalledWith(INBOX_PROJECT_ID, "rel-1", true));
      fireEvent.click(within(map()).getByRole("button", { name: /related to.*Related/ }));
      expect(within(details()).getByText("Similarity 0.61", { exact: false })).toBeTruthy();
      // The filter isolates one tier.
      fireEvent.click(filter.getByRole("button", { name: /Agreed/ }));
      expect(within(map()).queryByRole("button", { name: /contradicts/ })).toBeNull();
    } finally { availability.mockRestore(); read.mockRestore(); tiered.mockRestore(); decide.mockRestore(); }
  });

  it("guides the user when there is nothing to show yet", async () => {
    renderApp(createPreviewClient(), "connections");
    expect(await screen.findByText("Nothing to connect yet")).toBeTruthy();
  });

  it("renders ideas as nodes and typed relations as edges whose geometry differs by kind", async () => {
    const { client, by } = await graph();
    await client.createRelation({ kind: "extends", sourceObjectId: by("Faster capture").id, targetObjectId: by("Graph notes").id });
    await client.createRelation({ kind: "depends_on", sourceObjectId: by("Email Ignatov").id, targetObjectId: by("Faster capture").id });
    await client.createRelation({ kind: "contradicts", sourceObjectId: by("Conflict handling").id, targetObjectId: by("Email Ignatov").id });
    await open(client);

    expect(map().querySelectorAll(".node")).toHaveLength(4);
    const kinds = [...map().querySelectorAll(".edge")].map((e) => e.getAttribute("data-kind")).sort();
    expect(kinds).toEqual(["contradicts", "depends_on", "extends"]);
    const dashes = new Set([...map().querySelectorAll(".edge")].map((e) => e.querySelector("path")?.getAttribute("stroke-dasharray") ?? "none"));
    expect(dashes.size).toBeGreaterThan(1); // not told apart by colour alone
    // directional kinds carry an arrowhead, a symmetric one has end bars instead of an arrow
    expect(map().querySelector('.edge[data-kind="extends"] path')?.getAttribute("marker-end")).toContain("m-extends");
    expect(map().querySelector('.edge[data-kind="contradicts"] path')?.getAttribute("marker-start")).toContain("m-contradicts");
  });

  it("names every node's kind by shape and exposes no edge text until something is selected", async () => {
    const { client, by } = await graph();
    await client.createRelation({ kind: "extends", sourceObjectId: by("Faster capture").id, targetObjectId: by("Graph notes").id });
    await open(client);

    expect(map().querySelector(".edge-label")).toBeNull();
    expect(new Set([...map().querySelectorAll(".shape")].map((s) => s.getAttribute("data-kind")))).toEqual(new Set(["idea", "task", "question", "note"]));
  });

  it("shows edge labels ONLY for the focus: a selected node's edges, or the selected edge", async () => {
    const { client, by } = await graph();
    await client.createRelation({ kind: "extends", sourceObjectId: by("Faster capture").id, targetObjectId: by("Graph notes").id });
    await client.createRelation({ kind: "depends_on", sourceObjectId: by("Email Ignatov").id, targetObjectId: by("Conflict handling").id });
    await open(client);

    fireEvent.click(node("Faster capture"));
    const labels = () => [...map().querySelectorAll(".edge-label")].map((l) => l.textContent);
    expect(labels()).toEqual(["extends"]);
    expect(map().querySelectorAll(".edge.dim")).toHaveLength(1);
    expect(map().querySelectorAll(".node.dim")).toHaveLength(2);

    fireEvent.click(edge("Email Ignatov depends on Conflict handling"));
    expect(labels()).toEqual(["depends on"]);
  });

  it("selecting a node shows its kind, title, body, and its connections grouped by relation", async () => {
    const { client, by } = await graph();
    await client.createRelation({ kind: "extends", sourceObjectId: by("Faster capture").id, targetObjectId: by("Graph notes").id });
    await open(client);

    fireEvent.click(node("Faster capture"));
    const panel = within(details());
    expect(panel.getByRole("heading", { name: "Faster capture", level: 2 })).toBeTruthy();
    expect(panel.getByText("Capture should be faster.")).toBeTruthy();
    expect(panel.getByText("Idea")).toBeTruthy();
    expect(panel.getByRole("button", { name: "Graph notes, extends" })).toBeTruthy();
  });

  it("selecting an edge explains its type, direction, origin and what it means", async () => {
    const { client, by } = await graph();
    await client.createRelation({ kind: "depends_on", sourceObjectId: by("Email Ignatov").id, targetObjectId: by("Faster capture").id });
    await open(client);

    fireEvent.click(edge("Email Ignatov depends on Faster capture"));
    const panel = within(details());
    expect(panel.getByText("Directional")).toBeTruthy();
    expect(panel.getByText("Email Ignatov → Faster capture")).toBeTruthy();
    expect(panel.getByText("Created by you")).toBeTruthy();
    expect(panel.getByText("The first needs the second to work, be valid or make sense.")).toBeTruthy();
  });

  it("a symmetric relation says it has no direction", async () => {
    const { client, by } = await graph();
    await client.createRelation({ kind: "related_to", sourceObjectId: by("Faster capture").id, targetObjectId: by("Graph notes").id });
    await open(client);

    fireEvent.click(map().querySelector(".edge-hit") as Element);
    expect(within(details()).getByText("No direction")).toBeTruthy();
    expect(within(details()).getByText(/↔.*\(no direction\)/)).toBeTruthy();
  });

  it("can be operated from the keyboard", async () => {
    const { client } = await graph();
    await open(client);

    fireEvent.keyDown(node("Email Ignatov"), { key: "Enter" });
    expect(within(details()).getByRole("heading", { name: "Email Ignatov", level: 2 })).toBeTruthy();
    expect(node("Email Ignatov").getAttribute("aria-pressed")).toBe("true");
    fireEvent.keyDown(node("Graph notes"), { key: " " });
    expect(within(details()).getByRole("heading", { name: "Graph notes", level: 2 })).toBeTruthy();
  });

  it("adds a connection FROM the selected idea, shows it as the user's, and persists it in the client", async () => {
    const { client, by } = await graph();
    await open(client);
    fireEvent.click(node("Faster capture"));

    const form = within(details()).getByRole("form", { name: "Add a connection" });
    fireEvent.change(within(form).getByLabelText("Relation"), { target: { value: "extends" } });
    fireEvent.change(within(form).getByLabelText("To"), { target: { value: by("Graph notes").id } });
    fireEvent.click(within(form).getByRole("button", { name: "Add connection" }));

    expect(await screen.findByText("Connection saved.")).toBeTruthy();
    expect(edge("Faster capture extends Graph notes")).toBeTruthy();
    expect(await client.listRelations()).toMatchObject([{ kind: "extends", sourceObjectId: by("Faster capture").id, targetObjectId: by("Graph notes").id, origin: "user" }]);
  });

  it("will not offer to connect an idea to itself", async () => {
    const { client, by } = await graph();
    await open(client);
    fireEvent.click(node("Faster capture"));

    const form = within(details()).getByRole("form", { name: "Add a connection" });
    const options = [...(within(form).getByLabelText("To") as HTMLSelectElement).options].map((o) => o.value);
    expect(options).not.toContain(by("Faster capture").id);
    expect(options).toHaveLength(3);
  });

  it("calls it 'Find connections' and says so when it finds nothing", async () => {
    const { client } = await graph({ inference: { proposals: () => [] } });
    await open(client);
    expect(screen.queryByText(/Infer/)).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Find connections" }));
    expect(await screen.findByText("No new connections found.")).toBeTruthy();
    expect(map().querySelector(".edge")).toBeNull();
  });

  it("shows connections the model proposed as Arthur's, with where they came from", async () => {
    const { client } = await graph({ inference: { proposals: (objects) => [{ sourceObjectId: objects[0]!.id, targetObjectId: objects[1]!.id, kind: "related_to" }] } });
    await open(client);

    fireEvent.click(screen.getByRole("button", { name: "Find connections" }));
    expect(await screen.findByText("Added 1 connection.")).toBeTruthy();
    fireEvent.click(map().querySelector(".edge-hit") as Element);
    expect(within(details()).getByText("Proposed by Arthur")).toBeTruthy();
    expect(within(details()).getByText(/checked it twice/)).toBeTruthy();
  });

  it("shows a loading state while finding connections and a readable error if the model output is rejected", async () => {
    const gate = deferred();
    const { client } = await graph({ inference: { error: new RelationError("llm_invalid_output", "The language model returned something that could not be trusted. Nothing was saved. Try again."), once: true } });
    const infer = client.inferRelations.bind(client);
    vi.spyOn(client, "inferRelations").mockImplementation(async (ids) => {
      await gate.promise;
      return infer(ids);
    });
    await open(client);

    fireEvent.click(screen.getByRole("button", { name: "Find connections" }));
    expect(await screen.findByText("Looking for connections…")).toBeTruthy();
    expect((screen.getByRole("button", { name: "Finding…" }) as HTMLButtonElement).disabled).toBe(true);
    gate.resolve();
    expect((await screen.findByRole("alert")).textContent).toContain("could not be trusted");
    expect(map().querySelector(".edge")).toBeNull();
  });

  it("can find connections for just the selected idea", async () => {
    const { client, by } = await graph();
    const infer = vi.spyOn(client, "inferRelations");
    await open(client);
    fireEvent.click(node("Email Ignatov"));

    fireEvent.click(within(details()).getByRole("button", { name: "Find for this idea" }));
    await waitFor(() => expect(infer).toHaveBeenCalledWith([by("Email Ignatov").id], { projectId: INBOX_PROJECT_ID })); // project-local
  });

  it("hiding a relation kind or an origin removes edges but NEVER moves a node", async () => {
    const { client, by } = await graph({ inference: { proposals: (objects) => [{ sourceObjectId: objects[0]!.id, targetObjectId: objects[2]!.id, kind: "related_to" }] } });
    await client.createRelation({ kind: "extends", sourceObjectId: by("Faster capture").id, targetObjectId: by("Graph notes").id });
    await client.inferRelations();
    await open(client);
    const before = positions();
    expect(map().querySelectorAll(".edge")).toHaveLength(2);

    fireEvent.click(within(screen.getByRole("group", { name: "Relation types" })).getByRole("button", { name: /extends/ }));
    expect(map().querySelectorAll(".edge")).toHaveLength(1);
    fireEvent.click(within(screen.getByRole("group", { name: "Show links by origin" })).getByRole("button", { name: "Yours" }));
    expect(map().querySelectorAll(".edge")).toHaveLength(0);
    expect(positions()).toEqual(before);

    fireEvent.click(within(screen.getByRole("group", { name: "Relation types" })).getByRole("button", { name: /extends/ }));
    fireEvent.click(within(screen.getByRole("group", { name: "Show links by origin" })).getByRole("button", { name: "All links" }));
    expect(map().querySelectorAll(".edge")).toHaveLength(2);
    expect(positions()).toEqual(before);
  });

  it("the legend states which relation types are shown, as pressed buttons with text names", async () => {
    const { client } = await graph();
    await open(client);
    const legend = within(screen.getByRole("group", { name: "Relation types" }));
    for (const label of ["related to", "extends", "depends on", "contradicts", "derived from", "duplicates", "supersedes"]) {
      expect(legend.getByRole("button", { name: label }).getAttribute("aria-pressed")).toBe("true");
    }
  });

  it("does not offer actions the client cannot perform: no remove, confirm, or set-current", async () => {
    const { client, by } = await graph();
    await client.createRelation({ kind: "extends", sourceObjectId: by("Faster capture").id, targetObjectId: by("Graph notes").id });
    await open(client);
    fireEvent.click(edge("Faster capture extends Graph notes"));

    expect(screen.queryByRole("button", { name: /remove|delete|dismiss|confirm|accept|make current/i })).toBeNull();
  });

  it("the nodes and edges are identical after the screen is reopened (state comes from the client, not the component)", async () => {
    const { client, by } = await graph();
    await client.createRelation({ kind: "extends", sourceObjectId: by("Faster capture").id, targetObjectId: by("Graph notes").id });
    const first = renderApp(client, "connections");
    await screen.findByRole("group", { name: "Knowledge map" });
    await waitFor(() => expect(screen.queryByText("Loading connections…")).toBeNull());
    const html = map().innerHTML;
    first.unmount();

    renderApp(client, "connections");
    await screen.findByRole("group", { name: "Knowledge map" });
    await waitFor(() => expect(screen.queryByText("Loading connections…")).toBeNull());
    expect(map().innerHTML).toBe(html);
  });

  it("never draws an edge whose idea it does not know", async () => {
    const { client, by } = await graph();
    const real = await client.createRelation({ kind: "extends", sourceObjectId: by("Faster capture").id, targetObjectId: by("Graph notes").id });
    const stale: ArthurClient = { ...client, listRelations: () => Promise.resolve([real, { ...real, id: "ghost", sourceObjectId: "gone" }]) };
    await open(stale);
    expect(map().querySelectorAll(".edge")).toHaveLength(1);
  });

  it("fills the map by itself after a capture made from this screen: capture, auto-organize, nodes", async () => {
    const client = createPreviewClient({ distillation: FOUR });
    renderApp(client, "connections");
    await screen.findByText("Nothing to connect yet");

    fireEvent.keyDown(window, { key: "n", ctrlKey: true });
    const dialog = screen.getByRole("dialog", { name: "Capture a thought" });
    fireEvent.change(within(dialog).getByLabelText("Thought"), { target: { value: TEXT } });
    fireEvent.click(within(dialog).getByRole("button", { name: /^Capture/ }));

    expect(await screen.findByRole("group", { name: "Knowledge map" })).toBeTruthy();
    await waitFor(() => expect(map().querySelectorAll(".node")).toHaveLength(4));
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("lists every connection as text too, and choosing one shows its details", async () => {
    const { client, by } = await graph();
    await client.createRelation({ kind: "extends", sourceObjectId: by("Faster capture").id, targetObjectId: by("Graph notes").id });
    await open(client);

    fireEvent.click(screen.getByRole("button", { name: "List" }));
    const list = screen.getByRole("list", { name: "Connections" });
    fireEvent.click(within(list).getByRole("button", { name: /Faster capture extends Graph notes/ }));
    expect(within(details()).getByText("Directional")).toBeTruthy();
    expect(within(details()).getByText("Faster capture → Graph notes")).toBeTruthy();
  });

  it("opens the idea or its history from a selected node", async () => {
    const { client } = await graph();
    await open(client);
    fireEvent.click(node("Email Ignatov"));

    fireEvent.click(within(details()).getByRole("button", { name: /1 revision/ }));
    expect(await screen.findByRole("heading", { name: "Evolution" })).toBeTruthy();
    expect(await screen.findByRole("heading", { name: "Email Ignatov", level: 2 })).toBeTruthy();
  });

  it("shows a relation added by background integration without the user doing anything", async () => {
    const { client: base, by } = await graph({ inference: { proposals: (objects) => [{ sourceObjectId: objects[0]!.id, targetObjectId: objects[1]!.id, kind: "related_to" }] } });
    const listeners = new Set<() => void>();
    const client: ArthurClient = { ...base, onGraphChanged: (listener) => (listeners.add(listener), () => listeners.delete(listener)) };
    await open(client);
    expect(map().querySelectorAll(".edge")).toHaveLength(0);
    expect(listeners.size).toBeGreaterThan(0); // the map and the idea summaries both listen

    // The native side integrated a new thought: the store now holds a MODEL relation, and tells the screen.
    await base.inferRelations(undefined, { projectId: INBOX_PROJECT_ID });
    for (const listener of listeners) listener();

    await waitFor(() => expect(map().querySelectorAll(".edge")).toHaveLength(1));
    expect(by("Faster capture")).toBeTruthy();
  });
});
