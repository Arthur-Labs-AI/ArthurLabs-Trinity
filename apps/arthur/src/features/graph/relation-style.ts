import { isSymmetricRelationKind, type CognitiveRelationOrigin } from "@arthur/contracts";
import type { ConnectionKind, ConnectionRelation } from "./connection-relations";
import { msg, lazyMessages } from "../../i18n";

/** Short, human wording for each kind (used in text, so meaning never depends on colour alone). */
export const RELATION_LABELS: Record<ConnectionKind, string> = lazyMessages({
  related_to: msg("related to"),
  extends: msg("extends"),
  depends_on: msg("depends on"),
  contradicts: msg("contradicts"),
  derived_from: msg("derived from"),
  duplicates: msg("duplicates"),
  supersedes: msg("supersedes"),
  supports: msg("supports"),
});

/** What the kind means, shown next to the manual-creation form. */
export const RELATION_MEANINGS: Record<ConnectionKind, string> = lazyMessages({
  related_to: msg("A general semantic link. No direction."),
  extends: msg("The first develops or adds detail to the second."),
  depends_on: msg("The first needs the second to work, be valid or make sense."),
  contradicts: msg("The two materially conflict. No direction."),
  derived_from: msg("The first was derived from the knowledge in the second."),
  duplicates: msg("The two say effectively the same thing. No direction."),
  supersedes: msg("The first replaces the second as the current knowledge."),
  supports: msg("The first provides evidence for the second."),
});

export const ORIGIN_LABELS: Record<CognitiveRelationOrigin, string> = lazyMessages({
  model: msg("Proposed by Arthur"),
  user: msg("Created by you"),
  system: msg("Created by Arthur"),
});

export function isDirectional(relation: Pick<ConnectionRelation, "kind">): boolean {
  return relation.kind === "supports" || !isSymmetricRelationKind(relation.kind);
}

/** "A extends B" for a directional edge, "A related to B" (either order) for a symmetric one. */
export function describeRelation(relation: ConnectionRelation, titleOf: (objectId: string) => string): string {
  return `${titleOf(relation.sourceObjectId)} ${RELATION_LABELS[relation.kind]} ${titleOf(relation.targetObjectId)}`;
}

/** How a directional relation reads from its target's side: "A extends B" is "B, extended by A". */
export const INVERSE_LABELS: Record<ConnectionKind, string> = lazyMessages({
  related_to: msg("related to"),
  extends: msg("extended by"),
  depends_on: msg("needed by"),
  contradicts: msg("contradicts"),
  derived_from: msg("source of"),
  duplicates: msg("duplicates"),
  supersedes: msg("superseded by"),
  supports: msg("supported by"),
});

/** The wording of a relation as seen from `viewpointId`. Symmetric kinds read the same from both ends. */
export function relationVerbFrom(relation: Pick<ConnectionRelation, "kind" | "sourceObjectId">, viewpointId: string): string {
  return relation.sourceObjectId === viewpointId ? RELATION_LABELS[relation.kind] : INVERSE_LABELS[relation.kind];
}

export type ArrowStyle = "chevron" | "triangle" | "hollow" | "stop" | "bars" | null;

/**
 * Edge geometry encodes the relation kind; colour only reinforces it. The same table draws the graph edges and the
 * legend/inspector swatches, so they can never disagree.
 */
export const RELATION_GEOMETRY: Record<ConnectionKind, { width: number; dash: string; round?: boolean; arrow: ArrowStyle; double?: boolean }> = {
  related_to: { width: 1.3, dash: "", arrow: null },
  extends: { width: 1.6, dash: "", arrow: "chevron" },
  depends_on: { width: 1.6, dash: "7 5", arrow: "triangle" },
  derived_from: { width: 1.7, dash: "1.5 5", round: true, arrow: "hollow" },
  contradicts: { width: 1.8, dash: "", arrow: "bars" },
  duplicates: { width: 4.2, dash: "", arrow: null, double: true },
  supersedes: { width: 1.7, dash: "", arrow: "stop" },
  supports: { width: 1.6, dash: "", arrow: "triangle" },
};
