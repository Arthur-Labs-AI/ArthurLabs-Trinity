import { invoke, isTauri } from "@tauri-apps/api/core";

export const kinds = ["supports", "extends", "depends_on", "contradicts", "derived_from", "duplicates", "supersedes"] as const;
export type RelationKind = (typeof kinds)[number];

export interface Span {
  field: "title" | "body";
  start_utf8: number;
  end_utf8: number;
  quote: string;
}
export interface ClaimNode {
  id: string;
  statement: string;
  title: string;
  objectId: string;
  revision: string;
  extractor: string;
  extractionStatus: "complete" | "partial" | "failed";
  anchors: Span[];
  context: Span[];
}
export interface Classification {
  provider: string;
  model: string;
  verdict: { state: string };
  confidence: number | null;
}
export interface Relation {
  verificationDiagnostics?: string[];
  evidencePolicy?: string;
  id: string;
  version: number;
  source: string;
  target: string;
  sourceObjectId: string;
  targetObjectId: string;
  createdAt: string;
  sourceStatement: string;
  targetStatement: string;
  sourceRevision: string;
  targetRevision: string;
  direction: "a_to_b" | "b_to_a" | "symmetric";
  kind: RelationKind;
  status: "verified" | "suggested" | "rejected" | "deferred" | "stale" | "review_required" | "superseded";
  diagnostic: boolean;
  reason: string;
  evidence: { claim: string; span: Span; role: string }[];
  classification: Classification | null;
  systemOne: Classification | null;
  verifier: string | null;
  updatedAt: string;
}
export interface GraphPage {
  nodes: ClaimNode[];
  relations: Relation[];
  nextNode: string | null;
  nextRelation: string | null;
}
interface ProcessingJob {
  id: string;
  state: string;
  attempt: number;
  event: { object: string; previous_revision: string | null; source: { revision: string } | null };
  diagnostic: { reasons: string[]; stage_requests: number; estimated_cost_microusd: number } | null;
}
export interface Processing {
  enrolled: boolean;
  running: boolean;
  phase: string | null;
  error: string | null;
  openaiConfigured: boolean;
  languageProvider?: "openai" | "opencode";
  languageProviderConfigured?: boolean;
  budgetUnlimited?: boolean;
  providerChanged?: boolean;
  drexConfigured: boolean;
  embeddingReady: boolean;
  maxBatchMicrousd: number;
  reservationStepMicrousd: number;
  remainingMicrousd: number;
  spend?: {
    reportedAtConfiguredRatesMicrousd: number;
    unresolvedUsageMicrousd: number;
    outstandingReservationsMicrousd: number;
    priorUnsettledEnvelopesMicrousd: number;
    providerInvoiceMicrousd: number | null;
  };
  progress: {
    events: number;
    dirty_sources: number;
    incomplete_sources: number;
    review_only_sources?: number;
    sources_without_complete_claims: number;
    can_resume: boolean;
    jobs: Record<string, number>;
    recent: ProcessingJob[];
  } | null;
}

export const cognitiveGraph = {
  available: isTauri,
  page: (projectId: string, nodesAfter: string | null = "", relationsAfter: string | null = "") =>
    invoke<GraphPage>("cg2_graph", { projectId, nodesAfter, relationsAfter }),
  history: (projectId: string, relationId: string, before?: number) =>
    invoke<Relation[]>("cg2_history", { projectId, relationId, before }),
  processing: (projectId: string) => invoke<Processing>("cg2_processing", { projectId }),
  configureDrex: (secret: string) => invoke<void>("cg2_configure_drex", { secret: secret || null }),
  start: (projectId: string, consent: boolean, authorizedMicrousd: number, languageProvider?: string, retryObject?: string) =>
    invoke<void>("cg2_start", { projectId, consent, authorizedMicrousd, languageProvider, retryObject }),
  cancel: (projectId: string) => invoke<void>("cg2_cancel", { projectId }),
};
