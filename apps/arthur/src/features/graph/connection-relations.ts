import { useCallback, useEffect, useMemo, useState } from "react";
import { RELATION_KINDS, type CognitiveRelation, type CognitiveRelationKind } from "@arthur/contracts";
import { cognitiveGraph, type Cg25Related, type Cg25Relation, type Cg25Tier, type Cg25View, type Relation } from "../../client/cognitive-graph";
import { useArthurClient } from "../../hooks/use-arthur-client";
import { useKnowledge } from "../knowledge/knowledge-context";
import { useProjects } from "../projects/projects-context";
import { useGraphState } from "./graph-context";
import { useRelationIndex } from "./relation-index";

export const CONNECTION_KINDS = [...RELATION_KINDS, "supports"] as const;
export type ConnectionKind = CognitiveRelationKind | "supports";
export type ConnectionRelation = Omit<CognitiveRelation, "kind"> & {
  kind: ConnectionKind;
  cg2?: Relation;
  /** CGv2.5 typed relation (Possible, Agreed or Confirmed). */
  cg25?: Cg25Relation;
  /** CGv2.5 Related: embedding similarity only, no typed relation. */
  related?: Cg25Related;
};
export type ConnectionStatus = "all" | "verified" | "suggested" | Cg25Tier;
export const CG25_TIERS: Cg25Tier[] = ["related", "possible", "agreed", "confirmed"];

export function tierOf(relation: ConnectionRelation): Cg25Tier | undefined {
  return relation.related ? "related" : relation.cg25?.tier;
}

export function matchesStatus(relation: ConnectionRelation, status: ConnectionStatus) {
  if (status === "all") return true;
  if ((CG25_TIERS as string[]).includes(status)) return tierOf(relation) === status;
  return relation.cg2?.status === status && !(status === "verified" && relation.cg2.diagnostic);
}

/** Maps the CGv2.5 view onto Connections edges. Symmetric relations keep their stored order. */
export function cg25Edges(view: Cg25View | undefined, own: ReadonlySet<string>): ConnectionRelation[] {
  if (!view) return [];
  const typed: ConnectionRelation[] = view.relations
    .filter((r) => own.has(r.source.object) && own.has(r.target.object))
    .map((r) => ({
      id: `cg25:${r.id}`,
      sourceObjectId: r.source.object,
      targetObjectId: r.target.object,
      kind: r.kind,
      createdAt: "",
      origin: "model",
      cg25: r,
    }));
  // A Related edge is shown only where no typed relation already links the two ideas.
  const linked = new Set(typed.map((r) => [r.sourceObjectId, r.targetObjectId].sort().join("|")));
  const related: ConnectionRelation[] = view.related
    .filter((r) => own.has(r.a) && own.has(r.b) && !linked.has([r.a, r.b].sort().join("|")))
    .map((r) => ({
      id: `cg25-related:${r.a}:${r.b}`,
      sourceObjectId: r.a,
      targetObjectId: r.b,
      kind: "related_to",
      createdAt: "",
      origin: "system",
      related: r,
    }));
  return [...typed, ...related];
}

/** Only Connections consumes this projection. The shared relation index remains legacy-only. */
export function useConnectionRelations() {
  const legacy = useRelationIndex();
  const { objects } = useKnowledge();
  const { activeProjectId, dataVersion } = useProjects();
  const { inferring, processing, relations } = useGraphState();
  const running = inferring || Boolean(processing?.running);
  const client = useArthurClient();
  const [read, setRead] = useState<{ project: string; eligible: boolean; edges: Relation[]; view?: Cg25View; objects: typeof objects; failed?: boolean }>();
  const [refreshVersion, bump] = useState(0);
  const refresh = useCallback(() => bump((version) => version + 1), []);

  useEffect(() => {
    if (!activeProjectId || client.kind === "preview" || !cognitiveGraph.available()) return;
    let current = true;
    let reading = false;
    const load = async () => {
      if (reading) return;
      reading = true;
      try {
        const eligible = Boolean(await client.getGraphEmbedding(activeProjectId));
        const edges: Relation[] = [];
        if (eligible) {
          let cursor: string | null = "";
          do {
            const page = await cognitiveGraph.page(activeProjectId, null, cursor);
            if (!current) return;
            edges.push(...page.relations);
            cursor = page.nextRelation;
          } while (cursor !== null);
        }
        // CGv2.5 view: absent on builds or projects without it; legacy edges still show.
        const view = eligible ? await cognitiveGraph.cg25(activeProjectId).catch(() => undefined) : undefined;
        if (current) setRead({ project: activeProjectId, eligible, edges, view, objects });
      } catch {
        if (current) setRead({ project: activeProjectId, eligible: true, edges: [], objects, failed: true });
      } finally {
        reading = false;
      }
    };
    void load();
    const timer = running ? window.setInterval(() => void load(), 900) : undefined;
    return () => { current = false; window.clearInterval(timer); };
  }, [activeProjectId, client, dataVersion, running, objects, relations, refreshVersion]);

  const scoped = read?.project === activeProjectId ? read : undefined;
  const cg2 = useMemo<ConnectionRelation[]>(() => {
    const own = new Set(objects.map((object) => object.id));
    return (scoped?.objects === objects ? scoped.edges : []).filter((edge) => own.has(edge.sourceObjectId) && own.has(edge.targetObjectId))
      .map((edge) => ({
        id: `cg2:${edge.id}`,
        sourceObjectId: edge.sourceObjectId,
        targetObjectId: edge.targetObjectId,
        kind: edge.kind,
        createdAt: edge.createdAt,
        origin: "model",
        cg2: edge,
      }));
  }, [scoped, objects]);
  const cg25 = useMemo<ConnectionRelation[]>(() => cg25Edges(scoped?.objects === objects ? scoped.view : undefined,
    new Set(objects.map((object) => object.id))), [scoped, objects]);
  const usable = useMemo<ConnectionRelation[]>(() => [...legacy.usable, ...cg2.filter((relation) =>
    matchesStatus(relation, "verified") || matchesStatus(relation, "suggested")), ...cg25], [legacy.usable, cg2, cg25]);
  const edgesOf = (id: string) => usable.filter((edge) => edge.sourceObjectId === id || edge.targetObjectId === id);
  return {
    ...legacy, usable, edgesOf, countOf: (id: string) => edgesOf(id).length, refresh,
    deferred: cg2.filter((edge) => edge.cg2?.status === "deferred"),
    eligible: scoped?.eligible ?? false, failed: scoped?.failed ?? false,
    /** True when the project has any CGv2.5 output; the tier filter then replaces the legacy one. */
    tiered: cg25.length > 0,
    tierCounts: CG25_TIERS.map((tier) => [tier, cg25.filter((edge) => tierOf(edge) === tier).length] as const),
    inspect: (id: string) => usable.find((edge) => edge.id === id) ?? cg2.find((edge) => edge.id === id && (edge.cg2?.status === "stale" || edge.cg2?.status === "deferred")),
  };
}
