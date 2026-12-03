import type { VoiceRecognitionSettings } from "@arthur/contracts";
import {
  INBOX_PROJECT_ID,
  MAX_INFERENCE_CANDIDATES,
  MAX_KNOWLEDGE_BODY_CHARS,
  MAX_KNOWLEDGE_TITLE_CHARS,
  MAX_MERGE_PARENTS,
  MAX_RELATIONS_PER_INFERENCE,
  MAX_REVISIONS_PER_OBJECT,
  canonicalRelationEnds,
  codePointLength,
  describeCognitiveQueryProblem,
  describeCreateCaptureInputProblem,
  describeCreateRelationInputProblem,
  describeProjectNameProblem,
  describeRevisionChangesProblem,
  describeSpanProblem,
  diffRevisionContent,
  isKnowledgeObjectKind,
  isRelationKind,
  isSymmetricRelationKind,
  sliceCodePoints,
  type Capture,
  type CognitiveAnswer,
  type CognitiveQuery,
  type CognitiveRelation,
  type CognitiveRelationOrigin,
  type CreateCaptureInput,
  type CreateRelationInput,
  type CreateRevisionInput,
  type KnowledgeObject,
  type KnowledgeObjectKind,
  type KnowledgeSummary,
  type MicrophonePermissionState,
  type OrganizationState,
  type Project,
  type GraphEmbeddingOption,
  type GraphEmbeddingSelection,
  type ProjectEmbedding,
  type ProjectGraph,
  type ProjectScope,
  type MergeRevisionsInput,
  type ObjectLineage,
  type RelationErrorCode,
  type RelationFilter,
  type RevisionChanges,
  type RevisionOrigin,
  type RuntimeInfo,
  type SyncStatus,
  type PairingView,
  type JoinView,
  type ConnectionTest,
  type AddressSaved,
  type SyncRun,
  type PairedDevicesView,
  type SemanticRecallStatus,
  type AiCapability,
  type AiConfig,
  type AiProviderId,
  type SpeechFailure,
  type SpeechStatus,
  type ProviderTestOutcome,
  AI_CAPABILITIES,
  type ThoughtRevision,
  type ApprovalInfo,
  type EvolutionBlocker,
  type EvolutionConsentKind,
  type EvolutionProviderStatus,
  type EvolutionStatus,
  type ProposalChange,
  type ProposalEvidence,
  type ProposalState,
  type RevisionProposal,
  type UnresolvedClaim,
  describeReviewInputProblem,
} from "@arthur/contracts";
import { AiSetupError, SpeechError, DistillationError, EvolutionError, LineageError, ProjectError, RecallError, RelationError, SyncError, PairingError, VoiceCaptureError, type ArthurClient } from "./arthur-client";

const DEFAULT_PREVIEW_INFO: RuntimeInfo = { appVersion: "0.0.0-preview", platform: "unknown" };
/** The preview has no change log, so it says so. Tests pass other states through `PreviewClientOptions.syncStatus`. */
const DEFAULT_PREVIEW_SYNC: SyncStatus = { enabled: false, journal: "off", pairing: "unavailable", pairedDevices: 0, lastSyncAt: null };

export interface PreviewVoiceOptions {
  /** Transcript the fake speech service "hears". Default: a fixed sentence. */
  transcript?: () => string;
  /** Make `startVoiceCapture` fail, e.g. to simulate a denied microphone permission. */
  startError?: VoiceCaptureError;
  /**
   * Make `finishVoiceCapture` fail, e.g. to simulate a network failure. A `stt_retryable` error behaves like the
   * native layer: the recording is kept for `retryVoiceTranscription` / `discardVoiceRecording`. Any other error is
   * final and keeps nothing.
   */
  finishError?: VoiceCaptureError;
  /**
   * What a retry does, in order, one entry per call; once the list is empty the retry succeeds. An entry is an error
   * to reject with (`stt_retryable` keeps the recording, anything else deletes it).
   */
  retryErrors?: VoiceCaptureError[];
  /**
   * The microphone permission the device reports. Shared, so a test can change it (for example after the user
   * "allowed" it in settings). Default `unknown`. A successful start makes it `granted`; a refused start makes it
   * `denied` unless the error says otherwise.
   */
  permission?: { current: MicrophonePermissionState };
  /** Called each time `openAppSettings` is used. */
  onOpenSettings?: () => void;
}

/** What the fake language model proposes. `evidence` must be a verbatim quote of the capture. */
export interface PreviewCandidate {
  kind: KnowledgeObjectKind;
  title: string;
  body: string;
  evidence: string;
}

export interface PreviewDistillationOptions {
  /** Default: one `note` covering the whole capture. */
  candidates?: (capture: Capture) => PreviewCandidate[];
  /** Make `distillCapture` fail, e.g. to simulate a provider error. Cleared after one use when `once` is true. */
  error?: DistillationError;
  once?: boolean;
}

/** What the fake language model proposes. Untrusted, like the native model output: `kind` is a plain string. */
export interface PreviewRelationProposal {
  sourceObjectId: string;
  targetObjectId: string;
  kind: string;
}

export interface PreviewInferenceOptions {
  /** Default: no relations, which is a valid answer. `objects` is the bounded candidate set. */
  proposals?: (objects: KnowledgeObject[], existing: CognitiveRelation[]) => PreviewRelationProposal[];
  /** Make `inferRelations` fail, e.g. to simulate a provider error. Cleared after one use when `once` is true. */
  error?: RelationError;
  once?: boolean;
}

export interface PreviewRecallOptions {
  /**
   * Supplies the answer to a question. The preview has no knowledge index and no answer model, so by default every question
   * resolves `insufficient_evidence` honestly. A test (or a clearly labelled demo) can supply a scripted result.
   */
  answer?: (query: CognitiveQuery, scope: CognitiveAnswer["scope"]) => CognitiveAnswer | Promise<CognitiveAnswer>;
  /** The starting semantic-Recall state. Default: OFF with nothing stored. */
  semantic?: Partial<SemanticRecallStatus>;
}

/** Scripts provider setup in memory. By default Setup is done and OpenAI is connected, so every other screen behaves as before. */
export interface PreviewAiOptions {
  setupCompleted?: boolean;
  /** Providers that have a stored credential. */
  credentials?: AiProviderId[];
  /** What `testProvider` answers per capability. Default `connected`. */
  testOutcomes?: Partial<Record<AiCapability, ProviderTestOutcome>>;
}

/** Scripts voice output in memory: what was spoken is recorded, and playback can be held open or made to fail. */
export interface PreviewSpeechOptions {
  /** Called with every text the client was asked to speak. */
  onSpeak?: (text: string) => void;
  /** Keep the session `playing` until `stopSpeech` is called. Otherwise it finishes straight away. */
  hold?: boolean;
  /** Make every session fail with this reason. */
  failure?: SpeechFailure;
}

/**
 * Scripts Automatic Thought Evolution in memory. The preview has no models, so by default nothing is ever suggested; a test (or a
 * clearly labelled demo) creates suggestions and waiting notes through the `controller` it passes in. The review rules (stale text,
 * one-click approval only on the text that was read, idempotent decisions, history) are the native ones.
 */
export interface PreviewEvolutionController {
  /** Stores a suggestion for an existing idea, as the native pipeline would after a passing check. Returns it. */
  propose: (input: { objectId: string; body: string; claimTitle?: string; claimBody?: string; captureId?: string; change?: ProposalChange; reasons?: string[] }) => RevisionProposal;
  /** Stores a note that is waiting for a decision WITHOUT any suggested text. */
  holdClaim: (input: { captureId: string; candidateObjectIds: string[]; title?: string; body?: string; reasons?: string[]; reframing?: boolean }) => UnresolvedClaim;
}

export interface PreviewEvolutionOptions {
  /** Starting state. By default everything is OFF and missing. */
  enabled?: boolean;
  consents?: Partial<Record<EvolutionConsentKind, boolean>>;
  /** Filled in by the client. */
  controller?: PreviewEvolutionController;
}

/** What the pretend new device shows when an invitation is started in the preview; omit it to stay "waiting". */
export interface PreviewPairingOptions {
  asks?: { name: string; fingerprint: string };
}

/** How the pretend group answers a join request; omit it to stay "connecting". */
export interface PreviewJoinOptions {
  answer?: "paired" | "rejected" | "failed";
}

/** How a manual sync ends in the preview; omit it for "done" with two items received and none sent. */
export interface PreviewSyncOptions {
  end?: SyncRun;
  /** How many received items the pretend device already keeps. */
  receivedUsed?: number;
}

/** The pretend paired device, and how a connection test to it ends; omit it for "ok". */
export interface PreviewLinkOptions {
  peer?: { name?: string; fingerprint: string; address?: string };
  test?: "ok" | "unreachable" | "not_trusted" | "no_address";
}

export interface PreviewClientOptions {
  graphEmbeddingOptions?: GraphEmbeddingOption[];
  info?: RuntimeInfo;
  syncStatus?: SyncStatus;
  pairing?: PreviewPairingOptions;
  join?: PreviewJoinOptions;
  link?: PreviewLinkOptions;
  sync?: PreviewSyncOptions;
  evolution?: PreviewEvolutionOptions;
  recall?: PreviewRecallOptions;
  ai?: PreviewAiOptions;
  speech?: PreviewSpeechOptions;
  voice?: PreviewVoiceOptions;
  distillation?: PreviewDistillationOptions;
  inference?: PreviewInferenceOptions;
  /** Injectable for deterministic tests. */
  newId?: () => string;
  now?: () => Date;
}

/** Native-free client for `vite dev` in a plain browser and for tests. Everything lives in memory only. */
const PREVIEW_GRAPH_OPTIONS: GraphEmbeddingOption[] = [
  { id: "qwen3-0.6b", provider: "local-qwen", model: "Qwen/Qwen3-Embedding-0.6B", label: "Qwen3-Embedding-0.6B", revision: null, dimensions: 1024, mode: "local", availability: "unsupported" },
  { id: "openai-small", provider: "openai", model: "text-embedding-3-small", label: "OpenAI text-embedding-3-small", revision: null, dimensions: 1536, mode: "cloud", availability: "unchecked" },
];

export function createPreviewClient(options: PreviewClientOptions = {}): ArthurClient {
  const info = options.info ?? DEFAULT_PREVIEW_INFO;
  let syncStatus: SyncStatus = options.syncStatus ?? DEFAULT_PREVIEW_SYNC;
  // Add-a-device: a small in-memory copy of the native behaviour (one invitation at a time).
  let pairing: PairingView = { state: "idle" };
  const finished = (state: PairingView["state"]): PairingView => ({ state });
  // Joining another device's group: one attempt at a time.
  let join: JoinView = { state: "idle" };
  // One manual sync at a time; it finishes on the first look after it starts.
  let run: SyncRun = { state: "idle" };
  let runEnds: SyncRun | null = null;
  // The pretend paired device (its address can be changed by hand).
  let removedPeer = false;
  let linkPeer: { name?: string; fingerprint: string; address?: string } = options.link?.peer ?? { name: "Pixel phone", fingerprint: "1111 2222 3333 4444", address: "192.168.1.7" };
  const newId = options.newId ?? (() => globalThis.crypto.randomUUID());
  const now = options.now ?? (() => new Date());
  const voice = options.voice ?? {};
  let integrationEnabled = false;
  let semantic: SemanticRecallStatus = {
    enabled: false,
    savedEnabled: false,
    savedModelKey: null,
    settingsCorrupt: false,
    activeModelKey: "preview:none",
    storedVectors: 0,
    storedVectorsAllKeys: 0,
    pendingObjects: 0,
    ...options.recall?.semantic,
  };
  let setupCompleted = options.ai?.setupCompleted ?? true;
  let defaultGraphEmbedding: GraphEmbeddingSelection | undefined;
  let languageProvider: AiProviderId = "openai";
  const credentials = new Set<AiProviderId>(options.ai?.credentials ?? ["openai"]);
  const aiConfig = (): AiConfig => ({
    setupCompleted,
    ...(defaultGraphEmbedding && { defaultGraphEmbedding }),
    providers: [
      { id: "openai", name: "OpenAI", hasCredential: credentials.has("openai") },
      { id: "drex", name: "Drex", hasCredential: credentials.has("drex") },
      { id: "opencode", name: "OpenCode Go", hasCredential: credentials.has("opencode") },
    ],
    capabilities: AI_CAPABILITIES.map((capability) => ({
      capability,
      provider: capability === "llm" ? languageProvider : "openai",
      providerName: capability === "llm" && languageProvider === "opencode" ? "OpenCode Go" : "OpenAI",
      models: capability === "llm" ? (languageProvider === "opencode" ? ["muse-spark-1.3-contributor"] : ["gpt-4.1-mini", "gpt-6-luna"]) : capability === "stt" ? ["gpt-4o-transcribe"] : capability === "tts" ? ["gpt-4o-mini-tts"] : ["text-embedding-3-small"],
      ...(capability === "tts" ? { voice: "alloy" } : {}),
      status: credentials.has(capability === "llm" ? languageProvider : "openai") ? ("ready" as const) : ("needsCredential" as const),
    })),
  });
  let speechStatus: SpeechStatus = { state: "idle", sessionId: 0, chunkIndex: 0, chunkCount: 0, truncated: false, outcome: null, failure: null, timings: { startupMs: 0, synthesisMs: 0, preparationMs: 0, timeToAudibleMs: 0, cleanupMs: 0 } };
  const speak = (text: string) => {
    if (text.trim().length === 0) return Promise.reject(new SpeechError("emptyText", "There is nothing to read aloud."));
    options.speech?.onSpeak?.(text);
    const sessionId = speechStatus.sessionId + 1;
    // Without a credential the real native layer fails the session the same way, before any provider call.
    const failure = !credentials.has("openai") ? ("notConfigured" as const) : (options.speech?.failure ?? null);
    const base = { ...speechStatus, sessionId, chunkIndex: 0, chunkCount: 1, truncated: false };
    speechStatus = failure ? { ...base, state: "idle", outcome: "failed", failure } : options.speech?.hold ? { ...base, state: "playing", outcome: null, failure: null } : { ...base, state: "idle", outcome: "finished", failure: null };
    return Promise.resolve({ sessionId, chunkCount: 1, truncated: false });
  };
  const distillation = { ...options.distillation };
  const inference = { ...options.inference };
  const captures: Capture[] = [];
  /** Projects in creation order. The Inbox is always first, never archived, never renamed. */
  const graphOptions = options.graphEmbeddingOptions ?? PREVIEW_GRAPH_OPTIONS;
  const graphSettings = new Map<string, ProjectEmbedding>();
  function previewSelection(selection: GraphEmbeddingSelection): ProjectEmbedding {
    const model = graphOptions.find((item) => item.id === selection.optionId);
    if (!model || !selection.confirmed || (model.mode === "cloud") !== selection.cloudConsent) {
      throw projectProblem("graph_embedding_selection_required", "Confirm the locked model and any required cloud permission.");
    }
    if (model.availability !== "available" && model.availability !== "unchecked") {
      throw new ProjectError("graph_embedding_unavailable", "This model is unavailable in preview.", {
        code: "graph_embedding_unavailable", message: "This model is unavailable in preview.", availability: model.availability,
      });
    }
    const { provider, model: modelId, revision, dimensions, mode } = model;
    return {
      identity: { provider, model: modelId, revision, dimensions, mode, distanceMetric: "cosine", inputTemplate: "cg2.embedding.1", selectedAt: now().toISOString() },
      cloudConsent: selection.cloudConsent, availability: "available", initialization: "pendingIndex",
    };
  }
  const projects: { id: string; name: string; createdAt: string; updatedAt: string; archivedAt: string | null }[] = [
    { id: INBOX_PROJECT_ID, name: "Inbox", createdAt: "1970-01-01T00:00:00Z", updatedAt: "1970-01-01T00:00:00Z", archivedAt: null },
  ];
  let activeProjectId = INBOX_PROJECT_ID;
  /** Newest distillation first, like the native store. Zero-object runs are remembered too. */
  const runs: { captureId: string; objects: KnowledgeObject[] }[] = [];
  /** Oldest first, like the native store. */
  const relations: CognitiveRelation[] = [];
  /** Per object: its revisions (oldest first) and which one is current. The object in `runs` is a projection of it. */
  const lineages = new Map<string, { revisions: ThoughtRevision[]; current: string }>();
  let voiceRecognition: VoiceRecognitionSettings = { mode: "cloud", modelState: "missing", receivedBytes: 0, totalBytes: 59707625 };
  let recording = false;
  let recordingProjectId = INBOX_PROJECT_ID;
  let startedAt = 0;
  /** A recording kept after a retryable transcription failure. Nothing about the audio itself is modelled. */
  let kept = false;
  const retryErrors = [...(voice.retryErrors ?? [])];
  const permission = voice.permission ?? { current: "unknown" as MicrophonePermissionState };
  /** The latest failure per capture, like the native `organization_failures`. A success clears it. */
  const failures = new Map<string, NonNullable<OrganizationState["failure"]>>();

  const remember = (captureId: string, failure: DistillationError): void => {
    if (failure.code === "capture_not_found") return;
    failures.set(captureId, { code: failure.code, message: failure.message, failedAt: now().toISOString() });
  };

  const append = (input: CreateCaptureInput): Capture => {
    const projectId = input.projectId ?? INBOX_PROJECT_ID;
    const project = projects.find((candidate) => candidate.id === projectId);
    if (!project) throw new Error("Invalid capture: project does not exist");
    if (project.archivedAt !== null) throw new Error("Invalid capture: project is archived");
    const capture: Capture = { id: newId(), source: input.source, content: input.content, createdAt: now().toISOString(), projectId };
    captures.unshift(capture);
    return capture;
  };

  const allObjects = (): KnowledgeObject[] => runs.flatMap((run) => run.objects);
  const inProject = <T extends { projectId: string }>(items: T[], scope: ProjectScope | undefined): T[] =>
    scope?.projectId === undefined ? items : items.filter((item) => item.projectId === scope.projectId);

  // --- Projects: the same rules as the native store, in memory ------------------------------------------------
  const projectProblem = (code: ConstructorParameters<typeof ProjectError>[0], message: string): ProjectError => new ProjectError(code, message);
  const findProject = (projectId: string) => {
    const found = projects.find((project) => project.id === projectId);
    if (!found) throw projectProblem("project_not_found", "That project no longer exists.");
    return found;
  };
  const openProject = (projectId: string) => {
    const found = findProject(projectId);
    if (found.archivedAt !== null) throw projectProblem("project_archived", "That project is archived. Restore it first.");
    return found;
  };
  const toProject = (project: (typeof projects)[number]): Project => ({
    ...project,
    isInbox: project.id === INBOX_PROJECT_ID,
    captureCount: captures.filter((capture) => capture.projectId === project.id).length,
    objectCount: allObjects().filter((object) => object.projectId === project.id).length,
  });
  const cleanName = (name: string, exceptId?: string): string => {
    const problem = describeProjectNameProblem(name);
    if (problem) throw projectProblem("invalid_project", `That project name is not valid: ${problem}.`);
    const trimmed = name.trim();
    if (projects.some((project) => project.id !== exceptId && project.name.toLowerCase() === trimmed.toLowerCase())) {
      throw projectProblem("project_name_taken", "Another project already has that name.");
    }
    return trimmed;
  };
  const projectResult = <T,>(work: () => T): Promise<T> => {
    try {
      return Promise.resolve(work());
    } catch (failure) {
      return Promise.reject(failure);
    }
  };
  const activeProject = () => {
    const stored = projects.find((project) => project.id === activeProjectId);
    return stored && stored.archivedAt === null ? stored : findProject(INBOX_PROJECT_ID);
  };

  /**
   * Same rules as the native store: validate everything first, then write everything. Returns
   * every edge the inputs resolve to, and whether each was newly created.
   */
  const commitRelations = (
    inputs: CreateRelationInput[],
    origin: CognitiveRelationOrigin,
    invalid: RelationErrorCode,
  ): { relation: CognitiveRelation; created: boolean }[] => {
    const fail = (code: RelationErrorCode, reason: string): never => {
      throw new RelationError(code, `That relation is not valid: ${reason}.`);
    };
    const known = new Set(allObjects().map((object) => object.id));
    const seen = new Set<string>();
    const planned = inputs.map((input, index) => {
      const problem = describeCreateRelationInputProblem(input);
      if (problem) return fail(invalid, `relation ${index}: ${problem}`);
      if (!known.has(input.sourceObjectId) || !known.has(input.targetObjectId)) {
        throw new RelationError("object_not_found", "One of those knowledge objects no longer exists.");
      }
      const ends = canonicalRelationEnds(input.kind, input.sourceObjectId, input.targetObjectId);
      const key = `${input.kind}|${ends.sourceObjectId}|${ends.targetObjectId}`;
      if (seen.has(key)) return fail(invalid, `relation ${index} is a duplicate`);
      seen.add(key);
      return { kind: input.kind, ...ends };
    });

    return planned.map((ends) => {
      const existing = relations.find((r) => r.kind === ends.kind && r.sourceObjectId === ends.sourceObjectId && r.targetObjectId === ends.targetObjectId);
      if (existing) return { relation: existing, created: false };
      const relation: CognitiveRelation = { id: newId(), ...ends, createdAt: now().toISOString(), origin };
      relations.push(relation);
      return { relation, created: true };
    });
  };

  const touches = (relation: CognitiveRelation, objectId: string, direction: NonNullable<RelationFilter["direction"]>): boolean => {
    const symmetric = isSymmetricRelationKind(relation.kind);
    const outgoing = relation.sourceObjectId === objectId || (symmetric && relation.targetObjectId === objectId);
    const incoming = relation.targetObjectId === objectId || (symmetric && relation.sourceObjectId === objectId);
    return direction === "outgoing" ? outgoing : direction === "incoming" ? incoming : outgoing || incoming;
  };

  const relationsOf = (objectId: string, filter: RelationFilter | undefined): CognitiveRelation[] => {
    if (!allObjects().some((object) => object.id === objectId)) {
      throw new RelationError("object_not_found", "One of those knowledge objects no longer exists.");
    }
    if (filter?.kind !== undefined && !isRelationKind(filter.kind)) {
      throw new RelationError("invalid_relation", "That relation is not valid: unknown relation kind.");
    }
    return relations.filter((r) => touches(r, objectId, filter?.direction ?? "any") && (filter?.kind === undefined || r.kind === filter.kind));
  };

  // --- Thought Lineage: the same rules as the native store, in memory ---------------------------------------
  const lineageProblem = (reason: string): LineageError => new LineageError("invalid_revision", `That revision is not valid: ${reason}.`);
  const lineageOf = (objectId: string): { revisions: ThoughtRevision[]; current: string } => {
    const lineage = lineages.get(objectId);
    if (!lineage) throw new LineageError("object_not_found", "That knowledge object no longer exists.");
    return lineage;
  };
  const findRevision = (revisionId: string): ThoughtRevision => {
    for (const lineage of lineages.values()) {
      const found = lineage.revisions.find((revision) => revision.id === revisionId);
      if (found) return found;
    }
    throw new LineageError("revision_not_found", "That revision no longer exists.");
  };
  const ownRevision = (objectId: string, revisionId: string): ThoughtRevision => {
    const revision = findRevision(revisionId);
    if (revision.objectId !== objectId) throw lineageProblem("that revision belongs to a different object");
    return revision;
  };
  const validateContent = (content: { kind: unknown; title: unknown; body: unknown }): void => {
    if (!isKnowledgeObjectKind(content.kind)) throw lineageProblem("unknown kind");
    if (typeof content.title !== "string" || content.title.trim().length === 0) throw lineageProblem("title is empty");
    if (codePointLength(content.title) > MAX_KNOWLEDGE_TITLE_CHARS) throw lineageProblem("title is too long");
    if (typeof content.body !== "string" || content.body.trim().length === 0) throw lineageProblem("body is empty");
    if (codePointLength(content.body) > MAX_KNOWLEDGE_BODY_CHARS) throw lineageProblem("body is too long");
  };
  /** The one way a later revision comes into existence: validate everything, then write revision and pointer together. */
  const addRevision = (
    objectId: string,
    content: { kind: ThoughtRevision["kind"]; title: string; body: string },
    origin: RevisionOrigin,
    parents: ThoughtRevision[],
    makeCurrent: boolean,
  ): ThoughtRevision => {
    const lineage = lineageOf(objectId);
    if (lineage.revisions.length >= MAX_REVISIONS_PER_OBJECT) throw lineageProblem(`an object has at most ${MAX_REVISIONS_PER_OBJECT} revisions`);
    validateContent(content);
    if (origin === "merge" ? parents.length < 2 || parents.length > MAX_MERGE_PARENTS : parents.length !== 1) throw lineageProblem("wrong number of parent revisions");
    if (new Set(parents.map((parent) => parent.id)).size !== parents.length) throw lineageProblem("a parent revision is listed twice");
    const revision: ThoughtRevision = {
      id: `${objectId}:rev${lineage.revisions.length + 1}`,
      objectId,
      kind: content.kind,
      title: content.title,
      body: content.body,
      createdAt: now().toISOString(),
      origin,
      // Oldest parent first, whatever order the caller gave them.
      parentRevisionIds: [...parents].sort((a, b) => lineage.revisions.indexOf(a) - lineage.revisions.indexOf(b)).map((parent) => parent.id),
    };
    lineage.revisions.push(revision);
    if (makeCurrent) {
      lineage.current = revision.id;
      for (const run of runs) {
        const at = run.objects.findIndex((object) => object.id === objectId);
        if (at >= 0) run.objects[at] = { ...(run.objects[at] as KnowledgeObject), kind: revision.kind, title: revision.title, body: revision.body };
      }
    }
    return { ...revision };
  };
  const applyChanges = (base: ThoughtRevision, changes: RevisionChanges): { kind: ThoughtRevision["kind"]; title: string; body: string } => {
    const problem = describeRevisionChangesProblem(base, changes);
    if (problem) throw lineageProblem(problem);
    return { kind: changes.kind ?? base.kind, title: changes.title ?? base.title, body: changes.body ?? base.body };
  };
  const lineageResult = <T,>(work: () => T): Promise<T> => {
    try {
      return Promise.resolve(work());
    } catch (failure) {
      return Promise.reject(failure);
    }
  };


  // --- Automatic Thought Evolution (review-first): the same rules as the native store, in memory ------------------
  const evolutionDisclosure = {
    identity: { version: "drex-identity-v1", points: ["To decide whether a new note updates an existing idea, Arthur sends Drex (NaceAI) the new claim’s title, text and supporting quote, plus the titles and text of up to four candidate ideas from the same project.", "Drex processes the request in the cloud. A saved Drex key or permission for Automatic Connections does not grant permission for this feature.", "Turning off Thought Evolution or withdrawing permission stops future requests. It does not delete anything the provider may already hold."] },
    synthesis: { version: "openai-synthesis-2026-10-v1", points: ["To suggest an updated version of an idea, Arthur sends OpenAI the idea's text, short quotes that support it and your new note.", "What comes back is only a suggestion. Nothing changes until you approve it."] },
    verification: { version: "openai-verification-samefamily-2026-10-v1", points: ["Before showing you a suggestion, Arthur asks OpenAI to check it.", "The checker is the same model family that wrote the suggestion. It is a self-check, not an independent review. Read every suggestion before you approve it."] },
  } as const;
  const evolution = {
    enabled: options.evolution?.enabled ?? false,
    consents: { identity: false, synthesis: false, verification: false, ...options.evolution?.consents } as Record<EvolutionConsentKind, boolean>,
  };
  const evolutionFail = (code: ConstructorParameters<typeof EvolutionError>[0], message: string, current: string | null = null): never => {
    throw new EvolutionError(code, message, current);
  };
  const providerStatus = (kind: EvolutionConsentKind, hasCredential: boolean): EvolutionProviderStatus => ({
    provider: kind === "identity" ? "Drex" : "OpenAI",
    consented: evolution.consents[kind],
    hasCredential,
    disclosureVersion: evolutionDisclosure[kind].version,
    disclosure: [...evolutionDisclosure[kind].points],
  });
  const evolutionBlockers = (): EvolutionBlocker[] => {
    const blockers: EvolutionBlocker[] = [];
    if (!evolution.consents.identity) blockers.push("drex_identity_consent");
    if (!credentials.has("drex")) blockers.push("drex_credential");
    if (!credentials.has("openai")) blockers.push("llm_credential");
    if (!evolution.consents.synthesis) blockers.push("synthesis_authorization");
    if (!evolution.consents.verification) blockers.push("verification_authorization");
    return blockers;
  };
  const evolutionStatus = (): EvolutionStatus => {
    const blockers = evolutionBlockers();
    return {
      enabled: evolution.enabled,
      mode: "review_first",
      ready: blockers.length === 0,
      active: evolution.enabled && blockers.length === 0,
      blockers,
      identity: providerStatus("identity", credentials.has("drex")),
      synthesis: providerStatus("synthesis", credentials.has("openai")),
      verification: providerStatus("verification", credentials.has("openai")),
      sameFamilyVerification: true,
    };
  };

  interface HeldClaim {
    pendingId: string;
    captureId: string;
    ordinal: number;
    title: string;
    body: string;
    sourceStart: number;
    sourceEnd: number;
    candidates: string[];
    reasons: string[];
    reframing: boolean;
    state: "open" | "deferred" | "accepted" | "separated";
    createdAt: string;
  }
  interface StoredProposal {
    id: string;
    pendingId: string;
    objectId: string;
    baseRevisionId: string;
    change: ProposalChange;
    kind: KnowledgeObjectKind;
    title: string;
    body: string;
    state: ProposalState;
    userEdited: boolean;
    finalBody: string | null;
    resultRevisionId: string | null;
    createdAt: string;
    reviewedAt: string | null;
  }
  const heldClaims: HeldClaim[] = [];
  const proposalRecords: StoredProposal[] = [];
  const approvals: (ApprovalInfo & { objectId: string })[] = [];

  const objectProject = (objectId: string): string => allObjects().find((object) => object.id === objectId)?.projectId ?? INBOX_PROJECT_ID;
  const claimProject = (claim: HeldClaim): string => captures.find((capture) => capture.id === claim.captureId)?.projectId ?? INBOX_PROJECT_ID;
  const claimView = (claim: HeldClaim) => ({
    pendingId: claim.pendingId,
    captureId: claim.captureId,
    ordinal: claim.ordinal,
    kind: "idea" as const,
    title: claim.title,
    body: claim.body,
    sourceStart: claim.sourceStart,
    sourceEnd: claim.sourceEnd,
    reasons: [...claim.reasons],
    state: claim.state,
  });
  const proposalView = (record: StoredProposal): RevisionProposal => {
    const claim = heldClaims.find((candidate) => candidate.pendingId === record.pendingId) as HeldClaim;
    const lineage = lineages.get(record.objectId);
    const current = lineage?.revisions.find((revision) => revision.id === lineage.current);
    const project = projects.find((candidate) => candidate.id === claimProject(claim));
    const proposed = { kind: record.kind, title: record.title, body: record.body };
    const blocked = !current ? ("object_missing" as const) : objectProject(record.objectId) !== claimProject(claim) ? ("claim_moved" as const) : project?.archivedAt ? ("project_archived" as const) : null;
    const evidence: ProposalEvidence[] = [{ role: "claim", captureId: claim.captureId, start: claim.sourceStart, end: claim.sourceEnd }];
    return {
      id: record.id,
      state: record.state,
      change: record.change,
      objectId: record.objectId,
      projectId: claimProject(claim),
      projectArchived: project?.archivedAt != null,
      baseRevisionId: record.baseRevisionId,
      current: current ? { revisionId: current.id, kind: current.kind, title: current.title, body: current.body, origin: current.origin } : null,
      proposed,
      diff: current ? diffRevisionContent(current, { id: "proposed", ...proposed }) : null,
      verification: { mode: "same_family_review", status: "passed", synthesisModel: "gpt-6-luna", verifierModel: "gpt-6-luna" },
      claim: claimView(claim),
      evidence,
      stale: !current || current.id !== record.baseRevisionId,
      blocked,
      userEdited: record.userEdited,
      finalBody: record.finalBody,
      resultRevisionId: record.resultRevisionId,
      createdAt: record.createdAt,
      reviewedAt: record.reviewedAt,
    };
  };
  const unresolvedView = (claim: HeldClaim): UnresolvedClaim => {
    const proposal = proposalRecords.find((record) => record.pendingId === claim.pendingId);
    const project = projects.find((candidate) => candidate.id === claimProject(claim));
    return {
      claim: claimView(claim),
      projectId: claimProject(claim),
      projectArchived: project?.archivedAt != null,
      dueAt: null,
      createdAt: claim.createdAt,
      candidates: claim.candidates.flatMap((objectId) => {
        const lineage = lineages.get(objectId);
        const current = lineage?.revisions.find((revision) => revision.id === lineage.current);
        return current ? [{ objectId, title: current.title, currentRevisionId: current.id }] : [];
      }),
      proposalId: proposal?.id ?? null,
      proposalState: proposal?.state ?? null,
      reframing: claim.reframing,
    };
  };
  const holdClaimRecord = (input: { captureId: string; candidates: string[]; title: string; body: string; reasons: string[]; reframing: boolean }): HeldClaim => {
    const capture = captures.find((candidate) => candidate.id === input.captureId);
    if (!capture) throw new Error("Invalid note: the capture does not exist");
    const claim: HeldClaim = {
      pendingId: newId(),
      captureId: input.captureId,
      ordinal: heldClaims.filter((candidate) => candidate.captureId === input.captureId).length,
      title: input.title,
      body: input.body,
      sourceStart: 0,
      sourceEnd: Math.max(1, [...capture.content].length),
      candidates: input.candidates,
      reasons: input.reasons,
      reframing: input.reframing,
      state: "open",
      createdAt: now().toISOString(),
    };
    heldClaims.push(claim);
    return claim;
  };
  const requireRecord = (id: string): StoredProposal => {
    const record = proposalRecords.find((candidate) => candidate.id === id);
    if (!record) return evolutionFail("proposal_not_found", "That suggestion no longer exists.");
    return record;
  };
  const closeRecord = (record: StoredProposal, state: ProposalState, patch: Partial<StoredProposal> = {}): void => {
    Object.assign(record, { state, reviewedAt: now().toISOString(), ...patch });
  };
  /** A new object from a waiting note, like the native `separate`: same project as the capture, its own history. */
  const separateClaim = (claim: HeldClaim): string => {
    const capture = captures.find((candidate) => candidate.id === claim.captureId) as Capture;
    const object: KnowledgeObject = {
      id: newId(),
      kind: "idea",
      title: claim.title,
      body: claim.body,
      createdAt: now().toISOString(),
      provenance: { captureId: claim.captureId, sourceStart: claim.sourceStart, sourceEnd: claim.sourceEnd },
      projectId: capture.projectId,
    };
    const initial: ThoughtRevision = { id: `${object.id}:rev1`, objectId: object.id, kind: object.kind, title: object.title, body: object.body, createdAt: object.createdAt, origin: "initial", provenance: { ...object.provenance }, parentRevisionIds: [] };
    lineages.set(object.id, { revisions: [initial], current: initial.id });
    const run = runs.find((candidate) => candidate.captureId === claim.captureId);
    if (run) run.objects.push(object);
    else runs.unshift({ captureId: claim.captureId, objects: [object] });
    claim.state = "separated";
    return object.id;
  };

  if (options.evolution?.controller) {
    options.evolution.controller.propose = (input) => {
      const lineage = lineageOf(input.objectId);
      const base = ownRevision(input.objectId, lineage.current);
      const capture = input.captureId ? captures.find((candidate) => candidate.id === input.captureId) : undefined;
      const source = capture ?? append({ source: "text", content: input.claimBody ?? input.body, projectId: objectProject(input.objectId) });
      const claim = holdClaimRecord({ captureId: source.id, candidates: [input.objectId], title: input.claimTitle ?? "New note", body: input.claimBody ?? input.body, reasons: input.reasons ?? ["review_required"], reframing: false });
      const record: StoredProposal = {
        id: newId(),
        pendingId: claim.pendingId,
        objectId: input.objectId,
        baseRevisionId: base.id,
        change: input.change ?? "additive",
        kind: base.kind,
        title: base.title,
        body: input.body,
        state: "open",
        userEdited: false,
        finalBody: null,
        resultRevisionId: null,
        createdAt: now().toISOString(),
        reviewedAt: null,
      };
      proposalRecords.push(record);
      return proposalView(record);
    };
    options.evolution.controller.holdClaim = (input) => {
      const claim = holdClaimRecord({ captureId: input.captureId, candidates: input.candidateObjectIds, title: input.title ?? "New note", body: input.body ?? "A note waiting for your decision.", reasons: input.reasons ?? ["ambiguous_target"], reframing: input.reframing ?? false });
      return unresolvedView(claim);
    };
  }

  const reviewProposal = (input: Parameters<ArthurClient["reviewRevisionProposal"]>[0]) => {
    const problem = describeReviewInputProblem(input);
    if (problem) return evolutionFail("invalid", problem);
    const record = requireRecord(input.proposalId);
    const claim = heldClaims.find((candidate) => candidate.pendingId === record.pendingId) as HeldClaim;
    const done = (applied: boolean, extra: { revisionId?: string; createdObjectId?: string } = {}) => ({ proposal: proposalView(record), applied, revisionId: extra.revisionId ?? null, createdObjectId: extra.createdObjectId ?? null });
    const same = (state: ProposalState) => record.state === state;
    // repeating a decision that was already made returns it; a different one is refused
    if (input.action === "approve" && same("approved") && !record.userEdited) return done(false);
    if (input.action === "edit_approve" && same("approved") && record.finalBody === (input.editedBody ?? "").trim()) return done(false);
    if (input.action === "reject" && same("rejected")) return done(false);
    if (input.action === "keep_separate" && same("separated")) return done(false, { createdObjectId: claim.state === "separated" ? (allObjects().find((o) => o.provenance.captureId === claim.captureId && o.title === claim.title)?.id ?? "") : "" });
    if (["approved", "rejected", "separated", "superseded"].includes(record.state)) return evolutionFail("already_resolved", `This suggestion was already ${record.state}.`);

    switch (input.action) {
      case "reject":
        closeRecord(record, "rejected");
        return done(true);
      case "defer":
        claim.state = "deferred";
        record.state = "deferred";
        return done(true);
      case "reopen":
        claim.state = "open";
        record.state = "open";
        return done(true);
      case "keep_separate": {
        if (projects.find((candidate) => candidate.id === claimProject(claim))?.archivedAt) return evolutionFail("blocked", "Restore the project to review this suggestion.");
        const createdObjectId = separateClaim(claim);
        closeRecord(record, "separated");
        return done(true, { createdObjectId });
      }
      case "approve":
      case "edit_approve": {
        const lineage = lineages.get(record.objectId);
        if (!lineage) return evolutionFail("blocked", "The idea this suggestion was written for no longer exists.");
        if (projects.find((candidate) => candidate.id === claimProject(claim))?.archivedAt) return evolutionFail("blocked", "Restore the project to review this suggestion.");
        if (objectProject(record.objectId) !== claimProject(claim)) return evolutionFail("blocked", "The note and the idea are no longer in the same project.");
        const current = ownRevision(record.objectId, lineage.current);
        const stale = (): never => evolutionFail("stale", "This idea changed after the suggestion was written. Read the current text and review it again.", current.id);
        if (input.reviewedRevisionId !== undefined && input.reviewedRevisionId !== current.id) stale();
        let body = record.body;
        if (input.action === "approve") {
          if (current.id !== record.baseRevisionId) stale();
        } else {
          body = (input.editedBody ?? "").trim();
        }
        if (body === current.body) return evolutionFail("invalid", "That change cannot be applied: the text is the same as the current text.");
        const revision = addRevision(record.objectId, { kind: current.kind, title: current.title, body }, "system", [current], true);
        claim.state = "separated" === claim.state ? claim.state : "accepted";
        const edited = input.action === "edit_approve" && body !== record.body;
        closeRecord(record, "approved", { userEdited: edited, finalBody: body, resultRevisionId: revision.id });
        approvals.push({ objectId: record.objectId, revisionId: revision.id, proposalId: record.id, userEdited: edited, approvedAt: record.reviewedAt as string, verificationMode: "same_family_review", synthesisModel: "gpt-6-luna" });
        return done(true, { revisionId: revision.id });
      }
    }
  };

  return {
    kind: "preview",
    capabilities: { voiceCapture: true, speechOutput: true },
    getRuntimeInfo: () => Promise.resolve(info),
    getSyncStatus: () => Promise.resolve(syncStatus),
    setSyncEnabled: (enabled) => {
      // Like the native layer: turning it on needs the change record to be running; turning it off always works.
      if (enabled && syncStatus.journal !== "active") {
        return Promise.reject(new SyncError("journal_unavailable", "Arthur is not keeping its change record on this device, so this cannot be turned on."));
      }
      syncStatus = { ...syncStatus, enabled };
      return Promise.resolve(syncStatus);
    },
    startPairing: () => {
      if (!syncStatus.enabled) return Promise.reject(new PairingError("sync_off", "Turn on \"Prepare this device for sync\" first."));
      if (pairing.state === "waiting" || pairing.state === "approval") return Promise.reject(new PairingError("already_running", "A device is already being added. Cancel it first to start a new code."));
      const asks = options.pairing?.asks;
      pairing = asks
        ? { state: "approval", code: "ARTHUR1:PREVIEW", secondsLeft: 300, pending: asks }
        : { state: "waiting", code: "ARTHUR1:PREVIEW", secondsLeft: 300 };
      return Promise.resolve(pairing);
    },
    getPairingStatus: () => Promise.resolve(pairing),
    decidePairing: (approve) => {
      if (pairing.state !== "approval") return Promise.reject(new PairingError("nothing_to_approve", "No device is waiting for approval."));
      pairing = finished(approve ? "paired" : "rejected");
      if (approve) syncStatus = { ...syncStatus, pairedDevices: syncStatus.pairedDevices + 1 };
      return Promise.resolve(pairing);
    },
    cancelPairing: () => {
      pairing = pairing.state === "waiting" || pairing.state === "approval" ? finished("cancelled") : { state: "idle" };
      return Promise.resolve(pairing);
    },
    joinPairing: (code, name) => {
      if (!syncStatus.enabled) return Promise.reject(new PairingError("sync_off", "Turn on \"Prepare this device for sync\" first."));
      if (name.trim().length === 0 || name.trim().length > 48) return Promise.reject(new PairingError("name_needed", "Give this device a name of up to 48 characters."));
      if (!/^ARTHUR1:\S+$/.test(code.replace(/\s+/g, ""))) return Promise.reject(new PairingError("invalid_code", "That code is not valid. Check that all of it was pasted."));
      if (join.state === "connecting") return Promise.reject(new PairingError("already_running", "This device is already trying to join. Cancel that first to try again."));
      if (syncStatus.pairedDevices > 0) return Promise.reject(new PairingError("already_paired", "This device already belongs to a group of devices, so it cannot join another."));
      join = { state: "connecting" };
      return Promise.resolve(join);
    },
    getJoinStatus: () => {
      // The pretend other device answers on the first look after the request.
      const answer = options.join?.answer;
      if (join.state === "connecting" && answer !== undefined) {
        join = answer === "failed" ? { state: "failed", reason: "unreachable" } : { state: answer };
        if (answer === "paired") syncStatus = { ...syncStatus, pairedDevices: 1 };
      }
      return Promise.resolve(join);
    },
    cancelJoin: () => {
      join = join.state === "connecting" ? { state: "cancelled" } : { state: "idle" };
      return Promise.resolve(join);
    },
    listPairedDevices: () => {
      const view: PairedDevicesView =
        syncStatus.pairedDevices > 0
          ? { listening: syncStatus.enabled ? "on" : "off", devices: [{ fingerprint: "AB12 CD34 EF56 7890", thisDevice: true, address: "192.168.1.5" }, { ...linkPeer, thisDevice: false }], receivedUsed: options.sync?.receivedUsed ?? 12, receivedLimit: 2000 }
          : { listening: "off", devices: [], receivedUsed: 0, receivedLimit: 2000 };
      if (removedPeer) view.removed = [{ fingerprint: linkPeer.fingerprint, ...(linkPeer.name !== undefined ? { name: linkPeer.name } : {}) }];
      return Promise.resolve(view);
    },
    removePairedDevice: (fingerprint) => {
      if (syncStatus.pairedDevices === 0 || fingerprint.replace(/\s/g, "").toLowerCase() !== linkPeer.fingerprint.replace(/\s/g, "").toLowerCase()) {
        return Promise.reject(new Error("Could not remove the device. Try again."));
      }
      syncStatus = { ...syncStatus, pairedDevices: 0 };
      removedPeer = true;
      return Promise.resolve();
    },
    reconnectPairedDevice: (fingerprint) => {
      if (!removedPeer || fingerprint.replace(/\s/g, "").toLowerCase() !== linkPeer.fingerprint.replace(/\s/g, "").toLowerCase()) {
        return Promise.reject(new Error("Could not reconnect the device. Try again."));
      }
      removedPeer = false;
      syncStatus = { ...syncStatus, pairedDevices: 1 };
      return Promise.resolve();
    },
    setPeerAddress: (fingerprint, address) => {
      const ok = /^(10\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.)\d{1,3}\.\d{1,3}(\.\d{1,3})?$/.test(address.trim()) || address.trim() === "127.0.0.1";
      const answer: AddressSaved = fingerprint.length === 0 ? { saved: false, reason: "not_paired" } : ok ? { saved: true } : { saved: false, reason: "invalid_address" };
      if (answer.saved) linkPeer = { ...linkPeer, address: address.trim() };
      return Promise.resolve(answer);
    },
    startSync: (fingerprint) => {
      if (run.state === "running") return Promise.resolve(run);
      if (!syncStatus.enabled) return Promise.resolve((run = { state: "failed", reason: "sync_off" }));
      if (fingerprint.length === 0) return Promise.resolve((run = { state: "failed", reason: "not_paired" }));
      runEnds = options.sync?.end ?? { state: "done", received: 2, sent: 0, needsAttention: false };
      run = { state: "running" };
      return Promise.resolve(run);
    },
    getSyncRun: () => {
      if (run.state === "running" && runEnds !== null) {
        run = runEnds;
        runEnds = null;
        if (run.state === "done") syncStatus = { ...syncStatus, lastSyncAt: "2026-11-10T12:00:00Z" };
      }
      return Promise.resolve(run);
    },
    clearSyncRun: () => {
      if (run.state !== "running") run = { state: "idle" };
      return Promise.resolve(run);
    },
    testConnection: (fingerprint) => {
      const how = options.link?.test ?? "ok";
      const answer: ConnectionTest = how === "ok" ? { result: "ok", millis: 12 } : { result: "failed", reason: how };
      return fingerprint.length > 0 ? Promise.resolve(answer) : Promise.resolve({ result: "failed", reason: "not_paired" });
    },
    createCapture: (input) => {
      const problem = describeCreateCaptureInputProblem(input);
      if (problem) return Promise.reject(new Error(`Invalid capture: ${problem}`));
      return projectResult(() => append(input));
    },
    getCaptures: (captureIds) => Promise.resolve(captures.filter((capture) => captureIds.includes(capture.id))),
    listCaptures: (scope) => Promise.resolve(inProject(captures, scope)),

    getVoiceRecognition: () => Promise.resolve(voiceRecognition),
    setVoiceRecognitionMode: (mode) => Promise.resolve(voiceRecognition = { ...voiceRecognition, mode }),
    checkSystemRecognition: () => Promise.resolve("unavailable"),
    downloadWhisperModel: () => Promise.resolve(voiceRecognition = { ...voiceRecognition, modelState: "ready", receivedBytes: voiceRecognition.totalBytes }),
    deleteWhisperModel: () => Promise.resolve(voiceRecognition = { ...voiceRecognition, modelState: "missing", receivedBytes: 0 }),
    startVoiceCapture: (projectId) => {
      if (recording) return Promise.reject(new VoiceCaptureError("already_recording", "A recording is already in progress."));
      kept = false; // starting over leaves the retry flow
      if (voice.startError) {
        if (permission.current !== "denied_permanently") permission.current = "denied";
        return Promise.reject(voice.startError);
      }
      permission.current = "granted";
      recordingProjectId = projectId ?? INBOX_PROJECT_ID;
      startedAt = Date.now();
      recording = true;
      return Promise.resolve();
    },
    getVoiceStatus: () => Promise.resolve({
      phase: recording ? "recording" : kept ? "retryable" : "idle",
      elapsedMs: recording ? Math.max(0, Date.now() - startedAt) : 0,
      level: 0,
    }),
    finishVoiceCapture: () => {
      if (!recording) return Promise.reject(new VoiceCaptureError("not_recording", "There is no recording in progress."));
      recording = false;
      if (voice.finishError) {
        kept = voice.finishError.code === "stt_retryable";
        return Promise.reject(voice.finishError);
      }
      const transcript = (voice.transcript?.() ?? "Preview voice capture.").trim();
      if (transcript.length === 0) {
        return Promise.reject(new VoiceCaptureError("empty_transcript", "No speech was recognised. Nothing was saved."));
      }
      return projectResult(() => append({ source: "voice", content: transcript, projectId: recordingProjectId }));
    },
    cancelVoiceCapture: () => {
      recording = false;
      return Promise.resolve();
    },
    retryVoiceTranscription: () => {
      if (!kept) return Promise.reject(new VoiceCaptureError("no_retained_recording", "That recording is no longer kept. Record it again, or type it."));
      const failure = retryErrors.shift();
      if (failure) {
        kept = failure.code === "stt_retryable";
        return Promise.reject(failure);
      }
      kept = false;
      const transcript = (voice.transcript?.() ?? "Preview voice capture.").trim();
      if (transcript.length === 0) return Promise.reject(new VoiceCaptureError("empty_transcript", "No speech was recognised. Nothing was saved."));
      return projectResult(() => append({ source: "voice", content: transcript, projectId: recordingProjectId }));
    },
    discardVoiceRecording: () => {
      kept = false;
      return Promise.resolve();
    },
    getMicrophonePermission: () => Promise.resolve(permission.current),
    openAppSettings: () => {
      voice.onOpenSettings?.();
      return Promise.resolve();
    },

    distillCapture: (captureId) => {
      const capture = captures.find((candidate) => candidate.id === captureId);
      if (!capture) return Promise.reject(new DistillationError("capture_not_found", "That capture no longer exists."));
      const existing = runs.find((run) => run.captureId === captureId);
      if (existing) return Promise.resolve([...existing.objects]);

      if (distillation.error) {
        const failure = distillation.error;
        if (distillation.once) delete distillation.error;
        remember(captureId, failure);
        return Promise.reject(failure);
      }

      const proposed = distillation.candidates?.(capture) ?? [
        { kind: "note" as const, title: sliceCodePoints(capture.content.trim(), 0, 60), body: capture.content.trim(), evidence: capture.content.trim() },
      ];
      const objects: KnowledgeObject[] = [];
      const characters = [...capture.content];
      for (const candidate of proposed) {
        // Same rule as the native resolver: the evidence must be found verbatim in the raw text.
        const needle = [...candidate.evidence.trim()];
        let start = -1;
        for (let from = 0; from + needle.length <= characters.length; from += 1) {
          if (needle.every((character, offset) => characters[from + offset] === character)) {
            start = from;
            break;
          }
        }
        const end = start + needle.length;
        if (needle.length === 0 || start < 0 || describeSpanProblem(capture.content, start, end) !== null) {
          const invalid = new DistillationError("llm_invalid_output", "The language model returned something that could not be trusted. Nothing was saved.");
          remember(captureId, invalid);
          return Promise.reject(invalid);
        }
        objects.push({
          id: newId(),
          kind: candidate.kind,
          title: candidate.title.trim(),
          body: candidate.body.trim(),
          createdAt: now().toISOString(),
          provenance: { captureId, sourceStart: start, sourceEnd: end },
          projectId: capture.projectId,
        });
      }
      objects.sort((a, b) => a.provenance.sourceStart - b.provenance.sourceStart);
      for (const object of objects) {
        const initial: ThoughtRevision = {
          id: `${object.id}:rev1`,
          objectId: object.id,
          kind: object.kind,
          title: object.title,
          body: object.body,
          createdAt: object.createdAt,
          origin: "initial",
          provenance: { ...object.provenance },
          parentRevisionIds: [],
        };
        lineages.set(object.id, { revisions: [initial], current: initial.id });
      }
      runs.unshift({ captureId, objects });
      failures.delete(captureId); // a success supersedes any failure
      return Promise.resolve([...objects]);
    },
    listKnowledgeObjects: (scope) => Promise.resolve(inProject(allObjects(), scope)),
    listOrganizationStates: (scope) =>
      Promise.resolve(
        inProject(captures, scope).map((capture): OrganizationState => {
          const run = runs.find((candidate) => candidate.captureId === capture.id);
          if (run) return { captureId: capture.id, status: "succeeded", objectCount: run.objects.length };
          const failure = failures.get(capture.id);
          return failure ? { captureId: capture.id, status: "failed", objectCount: 0, failure } : { captureId: capture.id, status: "pending", objectCount: 0 };
        }),
      ),
    getKnowledgeSummaries: (objectIds, scope) => {
      const wanted = objectIds === undefined ? null : new Set(objectIds);
      const summaries: KnowledgeSummary[] = [];
      for (const object of inProject(allObjects(), scope)) {
        if (wanted && !wanted.has(object.id)) continue;
        const lineage = lineages.get(object.id);
        const current = lineage?.revisions.find((revision) => revision.id === lineage.current);
        if (!lineage || !current) continue;
        const relationCount = relations.filter((relation) => relation.sourceObjectId === object.id || relation.targetObjectId === object.id).length;
        summaries.push({ objectId: object.id, relationCount, revisionCount: lineage.revisions.length, updatedAt: current.createdAt, currentRevisionId: current.id });
      }
      return Promise.resolve(summaries);
    },

    createRelation: (input) => {
      try {
        const [only] = commitRelations([input], "user", "invalid_relation");
        return Promise.resolve(only!.relation);
      } catch (failure) {
        return Promise.reject(failure);
      }
    },
    listRelations: () => Promise.resolve([...relations]),
    getObjectRelations: (objectId, filter) => {
      try {
        return Promise.resolve(relationsOf(objectId, filter));
      } catch (failure) {
        return Promise.reject(failure);
      }
    },
    getObjectNeighbors: (objectId, filter) => {
      try {
        const neighborIds = new Set(relationsOf(objectId, filter).map((r) => (r.sourceObjectId === objectId ? r.targetObjectId : r.sourceObjectId)));
        return Promise.resolve(allObjects().filter((object) => neighborIds.has(object.id)));
      } catch (failure) {
        return Promise.reject(failure);
      }
    },
    inferRelations: (objectIds, scope) => {
      try {
        if (inference.error) {
          const failure = inference.error;
          if (inference.once) delete inference.error;
          throw failure;
        }
        // Candidate set: requested objects first, then the most recent others, up to the hard limit.
        // Project-local, like the native layer: one project only (given, else the requested objects', else the Inbox).
        const requested = new Set(objectIds ?? []);
        const owners = new Set<string>();
        for (const id of requested) {
          const owner = allObjects().find((object) => object.id === id);
          if (!owner) throw new RelationError("object_not_found", "One of those knowledge objects no longer exists.");
          owners.add(owner.projectId);
        }
        if (scope?.projectId !== undefined) {
          if (!projects.some((project) => project.id === scope.projectId)) throw new RelationError("invalid_relation", "That relation is not valid: unknown project.");
          if ([...owners].some((owner) => owner !== scope.projectId)) throw new RelationError("invalid_relation", "That relation is not valid: the requested objects are not all in that project.");
        } else if (owners.size > 1) {
          throw new RelationError("invalid_relation", "That relation is not valid: the requested objects belong to different projects.");
        }
        const everything = inProject(allObjects(), { projectId: scope?.projectId ?? [...owners][0] ?? INBOX_PROJECT_ID });
        if (requested.size > MAX_INFERENCE_CANDIDATES) throw new RelationError("invalid_relation", "That relation is not valid: too many objects requested.");
        if ([...requested].some((id) => !everything.some((object) => object.id === id))) {
          throw new RelationError("object_not_found", "One of those knowledge objects no longer exists.");
        }
        let room = MAX_INFERENCE_CANDIDATES - requested.size;
        const candidates = everything.filter((object) => requested.has(object.id) || (room > 0 && (room -= 1, true)));
        if (candidates.length < 2) return Promise.resolve([]);

        const ids = new Set(candidates.map((object) => object.id));
        const existing = relations.filter((r) => ids.has(r.sourceObjectId) && ids.has(r.targetObjectId));
        const proposals = inference.proposals?.(candidates, existing) ?? [];

        // Never trust the model: any bad proposal rejects the whole set.
        const untrusted = (reason: string): never => {
          throw new RelationError("llm_invalid_output", `The language model returned something that could not be trusted (${reason}). Nothing was saved. Try again.`);
        };
        if (proposals.length > MAX_RELATIONS_PER_INFERENCE) untrusted("too many relations");
        const valid = proposals.map((proposal, index) => {
          if (!isRelationKind(proposal.kind)) return untrusted(`relation ${index}: unknown relation kind`);
          if (!ids.has(proposal.sourceObjectId) || !ids.has(proposal.targetObjectId)) return untrusted(`relation ${index}: refers to an object that was not supplied`);
          return { kind: proposal.kind, sourceObjectId: proposal.sourceObjectId, targetObjectId: proposal.targetObjectId };
        });
        const added = commitRelations(valid, "model", "llm_invalid_output").filter((item) => item.created);
        return Promise.resolve(added.map((item) => item.relation));
      } catch (failure) {
        return Promise.reject(failure);
      }
    },
    getObjectLineage: (objectId) =>
      lineageResult((): ObjectLineage => {
        const lineage = lineageOf(objectId);
        return { objectId, currentRevisionId: lineage.current, revisions: lineage.revisions.map((revision) => ({ ...revision })) };
      }),
    listRevisions: (objectId) => lineageResult(() => lineageOf(objectId).revisions.map((revision) => ({ ...revision }))),
    getRevision: (revisionId) => lineageResult(() => ({ ...findRevision(revisionId) })),
    getRevisionParents: (revisionId) => lineageResult(() => findRevision(revisionId).parentRevisionIds.map((id) => ({ ...findRevision(id) }))),
    getRevisionChildren: (revisionId) =>
      lineageResult(() => {
        const revision = findRevision(revisionId);
        return lineageOf(revision.objectId)
          .revisions.filter((candidate) => candidate.parentRevisionIds.includes(revisionId))
          .map((child) => ({ ...child }));
      }),
    updateKnowledgeObject: (objectId, changes) =>
      lineageResult(() => {
        const lineage = lineageOf(objectId);
        const current = ownRevision(objectId, lineage.current);
        return addRevision(objectId, applyChanges(current, changes), "user_edit", [current], true);
      }),
    createRevisionFrom: (input: CreateRevisionInput) =>
      lineageResult(() => {
        lineageOf(input.objectId);
        const parent = ownRevision(input.objectId, input.parentRevisionId);
        return addRevision(input.objectId, applyChanges(parent, input.changes), "user_edit", [parent], input.makeCurrent === true);
      }),
    mergeRevisions: (input: MergeRevisionsInput) =>
      lineageResult(() => {
        lineageOf(input.objectId);
        const parents = input.parentRevisionIds.map((id) => ownRevision(input.objectId, id));
        return addRevision(input.objectId, input.result, "merge", parents, input.makeCurrent === true);
      }),
    diffRevisions: (oldRevisionId, newRevisionId) =>
      lineageResult(() => {
        const older = findRevision(oldRevisionId);
        const newer = findRevision(newRevisionId);
        if (older.objectId !== newer.objectId) throw lineageProblem("revisions of different objects cannot be compared");
        return diffRevisionContent(older, newer);
      }),

    getEvolutionStatus: () => Promise.resolve(evolutionStatus()),
    setEvolutionEnabled: (enabled) =>
      lineageResult(() => {
        if (enabled && evolutionBlockers().length > 0) evolutionFail("not_ready", `Automatic Thought Evolution needs: ${evolutionBlockers().join(", ")}.`);
        evolution.enabled = enabled;
        return evolutionStatus();
      }),
    setEvolutionConsent: (kind, granted, disclosureVersion) =>
      lineageResult(() => {
        if (granted && disclosureVersion !== evolutionDisclosure[kind].version) evolutionFail("disclosure_outdated", "The explanation you saw has changed. Read it again before agreeing.");
        evolution.consents[kind] = granted;
        return evolutionStatus();
      }),
    listRevisionProposals: (opts) =>
      Promise.resolve(
        proposalRecords
          .map(proposalView)
          .filter((view) => (opts?.projectId === undefined || view.projectId === opts.projectId) && (opts?.states === undefined || opts.states.length === 0 || opts.states.includes(view.state))),
      ),
    getRevisionProposal: (proposalId) => lineageResult(() => proposalView(requireRecord(proposalId))),
    reviewRevisionProposal: (input) => lineageResult(() => reviewProposal(input)),
    listUnresolvedClaims: (scope) => Promise.resolve(heldClaims.filter((claim) => claim.state === "open" || claim.state === "deferred").map(unresolvedView).filter((view) => scope?.projectId === undefined || view.projectId === scope.projectId)),
    resolveUnresolvedClaim: (input) =>
      lineageResult(() => {
        const claim = heldClaims.find((candidate) => candidate.pendingId === input.pendingId);
        if (!claim) return evolutionFail("proposal_not_found", "That note no longer exists.");
        const proposal = proposalRecords.find((record) => record.pendingId === claim.pendingId);
        if (claim.state === "separated" && input.action === "keep_separate") return { claimState: claim.state, createdObjectId: null, applied: false };
        if (claim.state === "accepted" || claim.state === "separated") return evolutionFail("already_resolved", "This note was already resolved.");
        if (input.action === "defer") claim.state = "deferred";
        else if (input.action === "reopen") claim.state = "open";
        else {
          if (projects.find((candidate) => candidate.id === claimProject(claim))?.archivedAt) return evolutionFail("blocked", "Restore the project to review this suggestion.");
          const createdObjectId = separateClaim(claim);
          if (proposal && (proposal.state === "open" || proposal.state === "deferred")) closeRecord(proposal, "superseded");
          return { claimState: "separated", createdObjectId, applied: true };
        }
        if (proposal && (proposal.state === "open" || proposal.state === "deferred")) proposal.state = claim.state === "deferred" ? "deferred" : "open";
        return { claimState: claim.state, createdObjectId: null, applied: true };
      }),
    listObjectApprovals: (objectId) => Promise.resolve(approvals.filter((approval) => approval.objectId === objectId).map(({ objectId: _object, ...info }) => info)),
    restoreRevision: (objectId, targetRevisionId, expectedCurrentRevisionId) =>
      lineageResult(() => {
        const lineage = lineageOf(objectId);
        if (lineage.current !== expectedCurrentRevisionId) evolutionFail("stale", "This idea changed since you opened its history. Open it again.", lineage.current);
        const current = ownRevision(objectId, lineage.current);
        const target = ownRevision(objectId, targetRevisionId);
        if (target.kind === current.kind && target.title === current.title && target.body === current.body) evolutionFail("invalid", "Nothing to undo: that is already the current text.");
        return addRevision(objectId, { kind: target.kind, title: target.title, body: target.body }, "merge", [current, target], true);
      }),

    listProjects: (options) =>
      projectResult(() => {
        const open = projects.filter((project) => options?.includeArchived === true || project.archivedAt === null);
        const rest = open.filter((project) => project.id !== INBOX_PROJECT_ID).sort((a, b) => a.name.toLowerCase().localeCompare(b.name.toLowerCase()));
        return [...open.filter((project) => project.id === INBOX_PROJECT_ID), ...rest].map(toProject);
      }),
    getProject: (projectId) => projectResult(() => toProject(findProject(projectId))),
    createProject: (name, selection) =>
      projectResult(() => {
        const trimmed = cleanName(name);
        const selected = selection ?? defaultGraphEmbedding;
        const embedding = selected ? previewSelection(selected) : null;
        const at = now().toISOString();
        const project = { id: newId(), name: trimmed, createdAt: at, updatedAt: at, archivedAt: null };
        projects.push(project);
        if (embedding) graphSettings.set(project.id, embedding);
        return toProject(project);
      }),
    listGraphEmbeddingOptions: () => Promise.resolve(graphOptions.map((option) => ({ ...option }))),
    // The preview has no native graph analysis: nothing is available and nothing is sent anywhere.
    graphAnalysisAvailable: () => false,
    getGraphPage: () => Promise.resolve({ nodes: [], relations: [], nextNode: null, nextRelation: null }),
    getRelationHistory: () => Promise.resolve([]),
    getGraphProcessing: () => Promise.reject(new Error("Graph analysis is not available in the preview.")),
    configureDrex: () => Promise.reject(new Error("Graph analysis is not available in the preview.")),
    startGraphAnalysis: () => Promise.reject(new Error("Graph analysis is not available in the preview.")),
    cancelGraphAnalysis: () => Promise.resolve(),
    getTieredGraph: () => Promise.reject(new Error("Graph analysis is not available in the preview.")),
    decideTieredRelation: () => Promise.reject(new Error("Graph analysis is not available in the preview.")),
    getGraphEmbedding: (projectId) => projectResult(() => {
      const project = findProject(projectId);
      const settings = graphSettings.get(projectId);
      return settings ? { ...settings, identity: { ...settings.identity }, initialization: project.archivedAt ? "paused" : settings.initialization } : null;
    }),
    initializeInboxGraph: (selection) => projectResult(() => {
      if (graphSettings.has(INBOX_PROJECT_ID)) throw projectProblem("graph_embedding_locked", "The Inbox embedding model is already locked.");
      const settings = previewSelection(selection);
      graphSettings.set(INBOX_PROJECT_ID, settings);
      return { ...settings, identity: { ...settings.identity } };
    }),
    setGraphEmbeddingConsent: (projectId, enabled) => projectResult(() => {
      const project = findProject(projectId);
      const current = graphSettings.get(projectId);
      if (!current) throw projectProblem("graph_paused", "Cognitive Graph setup is paused.");
      if (current.identity.mode !== "cloud") throw projectProblem("graph_embedding_selection_required", "Cloud permission applies to cloud models.");
      const settings: ProjectEmbedding = {
        ...current, cloudConsent: enabled, availability: enabled ? "available" : "unchecked",
        initialization: enabled && !project.archivedAt ? "pendingIndex" : "paused",
      };
      graphSettings.set(projectId, settings);
      return { ...settings, identity: { ...settings.identity } };
    }),
    renameProject: (projectId, name) =>
      projectResult(() => {
        const project = findProject(projectId);
        if (project.id === INBOX_PROJECT_ID) throw projectProblem("inbox_protected", "The Inbox cannot be renamed or archived.");
        const trimmed = cleanName(name, projectId);
        if (project.name !== trimmed) Object.assign(project, { name: trimmed, updatedAt: now().toISOString() });
        return toProject(project);
      }),
    archiveProject: (projectId) =>
      projectResult(() => {
        const project = findProject(projectId);
        if (project.id === INBOX_PROJECT_ID) throw projectProblem("inbox_protected", "The Inbox cannot be renamed or archived.");
        if (project.archivedAt === null) Object.assign(project, { archivedAt: now().toISOString(), updatedAt: now().toISOString() });
        if (activeProjectId === projectId) activeProjectId = INBOX_PROJECT_ID;
        return toProject(project);
      }),
    restoreProject: (projectId) =>
      projectResult(() => {
        const project = findProject(projectId);
        if (project.archivedAt !== null) Object.assign(project, { archivedAt: null, updatedAt: now().toISOString() });
        return toProject(project);
      }),
    moveCapture: (captureId, projectId) =>
      projectResult(() => {
        openProject(projectId);
        const at = captures.findIndex((capture) => capture.id === captureId);
        if (at < 0) throw projectProblem("capture_not_found", "That capture no longer exists.");
        // Only membership changes; the content, time and the objects distilled from it stay as they are.
        captures[at] = { ...(captures[at] as Capture), projectId };
        return captures[at] as Capture;
      }),
    moveKnowledgeObject: (objectId, projectId) =>
      projectResult(() => {
        openProject(projectId);
        for (const run of runs) {
          const at = run.objects.findIndex((object) => object.id === objectId);
          if (at >= 0) {
            const object = run.objects[at]!;
            if (object.projectId !== projectId) {
              const objects = allObjects();
              const conflicts = relations.flatMap((relation) => {
                if (relation.origin !== "user") return [];
                const otherId = relation.sourceObjectId === objectId ? relation.targetObjectId :
                  relation.targetObjectId === objectId ? relation.sourceObjectId : null;
                const peer = objects.find((candidate) => candidate.id === otherId);
                if (!peer || peer.projectId === projectId ||
                    ![object.projectId, peer.projectId, projectId].some((id) => graphSettings.has(id))) return [];
                return [{ relationId: relation.id, kind: relation.kind, otherObjectId: peer.id, otherTitle: peer.title, otherProjectId: peer.projectId }];
              });
              if (conflicts.length) {
                const message = "This move would leave manual relations across projects. Review the listed relations or choose a destination shared by their ideas.";
                throw new ProjectError("manual_edge_move_conflict", message, { code: "manual_edge_move_conflict", message, relations: conflicts });
              }
            }
            run.objects[at] = { ...(run.objects[at] as KnowledgeObject), projectId };
            return run.objects[at] as KnowledgeObject;
          }
        }
        throw projectProblem("object_not_found", "That idea no longer exists.");
      }),
    getActiveProject: () => projectResult(() => toProject(activeProject())),
    setActiveProject: (projectId) =>
      projectResult(() => {
        const project = openProject(projectId);
        activeProjectId = project.id;
        return toProject(project);
      }),
    getProjectGraph: (projectId) =>
      projectResult((): ProjectGraph => {
        findProject(projectId);
        const objects = allObjects();
        const own = objects.filter((object) => object.projectId === projectId);
        const ownIds = new Set(own.map((object) => object.id));
        const touching = relations.filter((relation) => ownIds.has(relation.sourceObjectId) || ownIds.has(relation.targetObjectId));
        const farIds = new Set(touching.flatMap((relation) => [relation.sourceObjectId, relation.targetObjectId]).filter((id) => !ownIds.has(id)));
        const externalObjects = objects
          .filter((object) => farIds.has(object.id))
          .map((object) => ({ id: object.id, kind: object.kind, title: object.title, projectId: object.projectId, projectName: findProject(object.projectId).name }));
        return { projectId, objects: own, relations: touching, externalObjects };
      }),
    // The preview has no native layer, no knowledge index and no answer model, so it can never produce evidence or an answer. It
    // validates the question and the project exactly like the native layer and says "insufficient evidence" honestly. (It never
    // returns a made-up answer.)
    ask: (query: CognitiveQuery): Promise<CognitiveAnswer> => {
      const problem = describeCognitiveQueryProblem(query);
      if (problem) return Promise.reject(new RecallError("invalid_query", `That question cannot be asked: ${problem}.`));
      let project: Project;
      try {
        project = toProject(findProject(query.scope.projectId));
      } catch {
        return Promise.reject(new RecallError("project_not_found", "That project does not exist."));
      }
      const scope = { projectId: project.id, projectName: project.name, archived: project.archivedAt !== null };
      if (options.recall?.answer) return Promise.resolve(options.recall.answer({ query: query.query.trim(), scope: { projectId: query.scope.projectId } }, scope));
      return Promise.resolve({
        query: query.query.trim(),
        scope,
        outcome: "insufficient_evidence",
        answer: null,
        evidence: [],
        diagnostics: {
          retrieval: { intent: {}, lexical: "skippedNoTerms", semantic: "disabled", semanticReason: null, semanticCoverage: null, embeddingRequests: 0, uploadedTexts: 0, sqlReads: 0 },
          enrichment: {},
          context: null,
          synthesis: { state: "skipped", reason: "noEvidence", model: null, retried: false, requests: 0, strippedRefs: 0, droppedParagraphs: 0, temporalCorrected: 0 },
          timings: {},
          counts: {},
          sqlReads: 0,
        },
      });
    },
    getGraphIntegration: () => Promise.resolve({ enabled: integrationEnabled, pending: 0 }),
    // The preview has no background worker and no model: it reports exactly that, with no runs.
    getGraphIntegrationDiagnostics: () =>
      Promise.resolve({
        workerActive: true,
        enabled: integrationEnabled,
        diagnosis: integrationEnabled ? { code: "NO_EVENTS_YET" as const, explanation: "No new or changed idea has been announced since Arthur started." } : { code: "DISABLED" as const, explanation: "Automatic Connections is off, so new ideas are not sent for connecting." },
        totals: { eventsEmitted: 0, eventsReceived: 0 },
        recentRuns: [],
        lastManual: null,
      }),
    setGraphIntegrationEnabled: (enabled) => {
      integrationEnabled = enabled;
      return Promise.resolve({ enabled, pending: 0 });
    },
    getSemanticRecallStatus: () => Promise.resolve({ ...semantic }),
    setSemanticRecallEnabled: (enabled) => {
      semantic = { ...semantic, enabled, savedEnabled: enabled, savedModelKey: semantic.activeModelKey };
      return Promise.resolve({ ...semantic });
    },
    purgeSemanticIndex: () => {
      semantic = { ...semantic, storedVectors: 0, storedVectorsAllKeys: 0, pendingObjects: 0 };
      return Promise.resolve({ ...semantic });
    },
    getAiConfig: () => Promise.resolve(aiConfig()),
    setCredential: (provider, secret, contributorConsent) => {
      if (provider === "opencode" && contributorConsent !== true) return Promise.reject(new Error("Contributor consent is required."));
      if (!/^[\x21-\x7e]+$/.test(secret.trim())) return Promise.reject(new AiSetupError("invalidCredentialFormat", "That doesn’t look like a valid key. Paste it exactly as the provider gave it."));
      credentials.add(provider);
      if (provider === "opencode") languageProvider = provider;
      return Promise.resolve(aiConfig());
    },
    hasCredential: (provider) => Promise.resolve(credentials.has(provider)),
    selectLanguageProvider: (provider, contributorConsent) => {
      if (provider === "opencode" && contributorConsent !== true) return Promise.reject(new AiSetupError("contributorConsentRequired", "Confirm the Muse Contributor training disclosure before using OpenCode Go."));
      if (!credentials.has(provider)) return Promise.reject(new AiSetupError("credentialRequired", "Add a key for this provider first."));
      languageProvider = provider;
      return Promise.resolve(aiConfig());
    },
    deleteCredential: (provider) => {
      credentials.delete(provider);
      return Promise.resolve(aiConfig());
    },
    testProvider: (capability) => Promise.resolve({ capability, outcome: credentials.has(capability === "llm" ? languageProvider : "openai") ? (options.ai?.testOutcomes?.[capability] ?? "connected") : "notConfigured" }),
    setDefaultGraphEmbedding: (selection) => {
      previewSelection(selection);
      defaultGraphEmbedding = { ...selection };
      return Promise.resolve(aiConfig());
    },
    completeSetup: () => {
      setupCompleted = true;
      return Promise.resolve(aiConfig());
    },
    speakText: (input) => speak(input.text),
    testVoice: () => speak("Hello, I'm Arthur. This is how I sound."),
    stopSpeech: () => {
      if (speechStatus.state !== "idle") speechStatus = { ...speechStatus, state: "idle", outcome: "stopped", failure: null };
      return Promise.resolve();
    },
    getSpeechStatus: () => Promise.resolve({ ...speechStatus }),
  };
}
