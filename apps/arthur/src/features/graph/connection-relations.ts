import { useCallback, useEffect, useMemo, useState } from "react";
import { RELATION_KINDS, type CognitiveRelation, type CognitiveRelationKind } from "@arthur/contracts";
import { cognitiveGraph, type Relation } from "../../client/cognitive-graph";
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
};
export type ConnectionStatus = "all" | "verified" | "suggested";

export function matchesStatus(relation: ConnectionRelation, status: ConnectionStatus) {
  return status === "all" || (relation.cg2?.status === status && !(status === "verified" && relation.cg2.diagnostic));
}

/** Only Connections consumes this projection. The shared relation index remains legacy-only. */
export function useConnectionRelations() {
  const legacy = useRelationIndex();
  const { objects } = useKnowledge();
  const { activeProjectId, dataVersion } = useProjects();
  const { inferring, processing, relations } = useGraphState();
  const running = inferring || Boolean(processing?.running);
  const client = useArthurClient();
  const [read, setRead] = useState<{ project: string; eligible: boolean; edges: Relation[]; objects: typeof objects; failed?: boolean }>();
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
        if (current) setRead({ project: activeProjectId, eligible, edges, objects });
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
  const usable = useMemo<ConnectionRelation[]>(() => [...legacy.usable, ...cg2.filter((relation) =>
    matchesStatus(relation, "verified") || matchesStatus(relation, "suggested"))], [legacy.usable, cg2]);
  const edgesOf = (id: string) => usable.filter((edge) => edge.sourceObjectId === id || edge.targetObjectId === id);
  return {
    ...legacy, usable, edgesOf, countOf: (id: string) => edgesOf(id).length, refresh,
    deferred: cg2.filter((edge) => edge.cg2?.status === "deferred"),
    eligible: scoped?.eligible ?? false, failed: scoped?.failed ?? false,
    inspect: (id: string) => usable.find((edge) => edge.id === id) ?? cg2.find((edge) => edge.id === id && (edge.cg2?.status === "stale" || edge.cg2?.status === "deferred")),
  };
}
