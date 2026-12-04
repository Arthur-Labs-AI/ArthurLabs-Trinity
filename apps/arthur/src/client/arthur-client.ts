import type {
  Cg25View,
  GraphPage,
  Processing,
  Relation as GraphRelation,
  Capture,
  CognitiveRelation,
  CreateCaptureInput,
  CreateRelationInput,
  CreateRevisionInput,
  DistillationErrorCode,
  KnowledgeObject,
  KnowledgeSummary,
  LineageErrorCode,
  MicrophonePermissionState,
  MergeRevisionsInput,
  ObjectLineage,
  OrganizationState,
  Project,
  ProjectErrorCode,
  ProjectErrorPayload,
  GraphEmbeddingOption,
  GraphEmbeddingSelection,
  ProjectEmbedding,
  ProjectGraph,
  ProjectScope,
  RecallErrorCode,
  SemanticRecallStatus,
  GraphIntegrationStatus,
  GraphDiagnostics,
  AiCapability,
  AiErrorCode,
  AiConfig,
  AiProviderId,
  LanguageProviderId,
  SpeakInput,
  SpeechErrorCode,
  SpeechStart,
  SpeechStatus,
  ProviderTestResult,
  CognitiveAnswer,
  CognitiveQuery,
  RelationErrorCode,
  RelationFilter,
  RevisionChanges,
  RevisionDiff,
  RuntimeInfo,
  SyncErrorCode,
  PairingErrorCode,
  PairingView,
  JoinView,
  PairedDevicesView,
  ConnectionTest,
  AddressSaved,
  SyncRun,
  SyncStatus,
  ThoughtRevision,
  VoiceCaptureErrorCode,
  VoiceCaptureStatus,
  VoiceRecognitionSettings,
  SpeechRecognitionMode,
  SpeechRecognitionLanguage,
  SystemSpeechStatus,
  ApprovalInfo,
  ClaimOutcome,
  EvolutionConsentKind,
  EvolutionErrorCode,
  EvolutionStatus,
  ProposalState,
  ResolveClaimInput,
  ReviewOutcome,
  ReviewProposalInput,
  RevisionProposal,
  UnresolvedClaim,
} from "@arthur/contracts";

/**
 * Which implementation backs the UI.
 * - `desktop`: Tauri shell on Linux/Windows (later macOS).
 * - `mobile`: Tauri shell on Android (later iOS).
 * - `preview`: plain browser or tests, no native layer.
 */
export const NEXUS_SENTRY_AGENTS = [
  { id: "opencode", name: "OpenCode" },
  { id: "deepseek", name: "DeepSeek" },
  { id: "glm", name: "GLM" },
  { id: "chatgpt", name: "ChatGPT" },
] as const;

export interface NexusConfig {
  nodePath: string;
  cliPath: string;
  projectsRoot: string;
  workspace: string;
  promptPath: string;
}

export interface NexusFinding {
  state?: string;
  title: string;
  severity: string;
}

/** Arthur's view of one Nexus Nova feature. */
export interface NexusSnapshot {
  phase: string;
  featurePhase?: string;
  kind?: string;
  driverActive: boolean;
  reason: { code?: string | null; message?: string | null } | null;
  completion: { eligible: boolean; message?: string | null; counts?: { required: number; verified: number } } | null;
  qa: { state: string; agents: string[]; repairs: number };
  findings: NexusFinding[];
  /** Set once the feature is accepted; the residual findings were accepted by Nexus's policy without a fix. */
  acceptance?: string | null;
  /** How many times finalizing was sent for this feature. */
  finalizations?: number;
  residualFindings?: NexusFinding[];
  /** Set when Nexus ended the feature with findings still open. This is not an acceptance. */
  finished?: { planVerified: boolean; cause?: string | null } | null;
  gate: { gateId: string; expired: boolean; escalations: number; codes?: string[]; findings: NexusFinding[] } | null;
  activity: { id: string; at: string; lane: string; title: string; severity: string }[];
}

export type SentryRequest =
  | { kind: "load" | "open" }
  | { kind: "setKey"; name: string; value: string }
  | { kind: "clearKey"; name: string }
  | { kind: "setModel"; agent: string; model: string }
  | { kind: "setEffort"; agent: string; level: string };

/** What the local Sentry app reports. Keys are write-only: only whether each one is stored. */
export interface SentryState {
  installed: boolean;
  running: boolean;
  keys: { name: string; label: string; configured: boolean; unreadable: boolean }[];
  agents: { id: string; label: string; model: string | null; effort: string; levels: string[] }[];
}

export interface NexusStudioState {
  defaults: NexusConfig;
  latestExport: string | null;
  run: {
    id: string;
    mode: string;
    config: NexusConfig;
    submittedAt: string;
    featureId: string | null;
    snapshot: NexusSnapshot | null;
    error: string | null;
    rejected: boolean;
    workspaceMissing?: boolean;
  } | null;
}

export type NexusRequest =
  | { kind: "load" | "retry" | "refresh" | "cancel" | "resume" | "finalize" | "repair" }
  | { kind: "submit"; config: NexusConfig };

export type ArthurClientKind = "desktop" | "mobile" | "preview";

/** What this client can do, so the UI can adapt without knowing which platform it is on. */
export interface ArthurClientCapabilities {
  readonly voiceCapture: boolean;
  /** Whether this device can speak an answer aloud (needs native audio output). */
  readonly speechOutput: boolean;
}

/** A voice capture attempt failed. `code` says why; `message` is safe to show to the user. */
export class VoiceCaptureError extends Error {
  readonly code: VoiceCaptureErrorCode;

  constructor(code: VoiceCaptureErrorCode, message: string) {
    super(message);
    this.name = "VoiceCaptureError";
    this.code = code;
  }
}

/** A distillation attempt failed. `code` says why; `message` is safe to show to the user. */
export class DistillationError extends Error {
  readonly code: DistillationErrorCode;

  constructor(code: DistillationErrorCode, message: string) {
    super(message);
    this.name = "DistillationError";
    this.code = code;
  }
}

/** A relation attempt (manual creation, query or inference) failed. `code` says why; `message` is safe to show. */
export class RelationError extends Error {
  readonly code: RelationErrorCode;

  constructor(code: RelationErrorCode, message: string) {
    super(message);
    this.name = "RelationError";
    this.code = code;
  }
}

/** A lineage operation failed. `code` says why; `message` is safe to show. */
export class LineageError extends Error {
  readonly code: LineageErrorCode;

  constructor(code: LineageErrorCode, message: string) {
    super(message);
    this.name = "LineageError";
    this.code = code;
  }
}

/**
 * An Automatic Thought Evolution operation failed (settings, consent, review, undo). `code` says why; `message` is safe to show.
 * `stale` carries the revision that is current now, so the UI can show the newer text and ask the person to review it again.
 */
export class EvolutionError extends Error {
  readonly code: EvolutionErrorCode;
  readonly currentRevisionId: string | null;

  constructor(code: EvolutionErrorCode, message: string, currentRevisionId: string | null = null) {
    super(message);
    this.name = "EvolutionError";
    this.code = code;
    this.currentRevisionId = currentRevisionId;
  }
}

/** A sync setting could not be changed. `code` says why; `message` is safe to show. */
export class SyncError extends Error {
  readonly code: SyncErrorCode;

  constructor(code: SyncErrorCode, message: string) {
    super(message);
    this.name = "SyncError";
    this.code = code;
  }
}

/** Adding a device could not be done. `code` says why; `message` is safe to show. */
export class PairingError extends Error {
  readonly code: PairingErrorCode;

  constructor(code: PairingErrorCode, message: string) {
    super(message);
    this.name = "PairingError";
    this.code = code;
  }
}

/** A project operation failed. `code` says why; `message` is safe to show. */
export class ProjectError extends Error {
  readonly code: ProjectErrorCode;

  constructor(code: ProjectErrorCode, message: string, readonly details?: ProjectErrorPayload) {
    super(message);
    this.name = "ProjectError";
    this.code = code;
  }
}

/** Ask Arthur could not be served at all (a bad question, an unknown project, an unreadable store). `message` is safe to show. */
/** Voice output refused a request before any provider call. Playback failures are not thrown: they are read from `getSpeechStatus`. */
export class SpeechError extends Error {
  readonly code: SpeechErrorCode;

  constructor(code: SpeechErrorCode, message: string) {
    super(message);
    this.name = "SpeechError";
    this.code = code;
  }
}

export class AiSetupError extends Error {
  readonly code: AiErrorCode;

  constructor(code: AiErrorCode, message: string) {
    super(message);
    this.name = "AiSetupError";
    this.code = code;
  }
}

export class RecallError extends Error {
  readonly code: RecallErrorCode;

  constructor(code: RecallErrorCode, message: string) {
    super(message);
    this.name = "RecallError";
    this.code = code;
  }
}

/**
 * The only way the product UI talks to Arthur.
 *
 * Components must not reach for localhost HTTP, Tailscale addresses, SQLite,
 * Android native APIs, microphones, speech providers or Node processes
 * (Repo Structure, Rule 5). Anything the UI needs is added here and
 * implemented per platform behind this interface.
 */
export interface ArthurClient {
  readonly kind: ArthurClientKind;
  readonly capabilities: ArthurClientCapabilities;
  getRuntimeInfo(): Promise<RuntimeInfo>;
  /** Whether the local change log is on and whether pairing is available. Read-only. */
  getSyncStatus(): Promise<SyncStatus>;
  /**
   * Saves the sync switch (off by default). Turning it on needs the local change record to be running (`journal_unavailable`
   * otherwise); turning it off always works. It stores a choice only: it starts no network activity and pairs nothing.
   */
  setSyncEnabled(enabled: boolean): Promise<SyncStatus>;
  /**
   * Starts a five-minute invitation to add another device (needs the sync switch on) and returns the code to enter on it.
   * Opens a listener only until the invitation ends.
   */
  startPairing(): Promise<PairingView>;
  /** The current invitation, for the screen to poll. Read-only. */
  getPairingStatus(): Promise<PairingView>;
  /** The person's answer for the device that is asking to join. */
  decidePairing(approve: boolean): Promise<PairingView>;
  /** Ends a live invitation, or clears the result of one that ended. */
  cancelPairing(): Promise<PairingView>;
  /** The native camera returns decoded text only. Available on mobile clients. */
  readonly pairingScanner?: {
    requestPermission(): Promise<boolean>;
    scan(): Promise<string>;
    cancel(): Promise<void>;
  };
  /** Asks to join the group of the device that showed `code`. Returns at once; poll `getJoinStatus`. Needs sync on. */
  joinPairing(code: string, name: string): Promise<JoinView>;
  getJoinStatus(): Promise<JoinView>;
  /** Stops a join in progress, or clears the result of one that ended. */
  cancelJoin(): Promise<JoinView>;
  /** The devices this one is paired with (this device first) and whether it is listening for them. Read-only. */
  listPairedDevices(): Promise<PairedDevicesView>;
  /** Disconnects a peer locally, keeping already received content. */
  removePairedDevice(fingerprint: string): Promise<void>;
  /** Undoes a removal made on this device: sync with that device may resume. Nothing new is trusted. */
  reconnectPairedDevice(fingerprint: string): Promise<void>;
  /** Connects to one paired device and checks that it answers as that device. Moves no user data. */
  testConnection(fingerprint: string): Promise<ConnectionTest>;
  /** Saves the network address a person typed for a paired device (only a private one, and only for a paired device). */
  setPeerAddress(fingerprint: string, address: string): Promise<AddressSaved>;
  /** Starts one manual sync with a paired device (both apps open, same network, sync on). Returns at once; poll `getSyncRun`. */
  startSync(fingerprint: string): Promise<SyncRun>;
  /** The sync in progress, or the result of the last one. Read-only. */
  getSyncRun(): Promise<SyncRun>;
  /** Clears the result of a finished sync. */
  clearSyncRun(): Promise<SyncRun>;
  /** Persists a capture before resolving; the store assigns its id and timestamp. */
  createCapture(input: CreateCaptureInput): Promise<Capture>;
  /**
   * The captures with these ids, newest first, from ONE request and from any project. Unknown ids are absent. This is how
   * provenance opens the original Capture even after the idea derived from it moved to another project.
   */
  getCaptures(captureIds: string[]): Promise<Capture[]>;
  /** Persisted captures, newest first. With `scope.projectId`, only that project's; omitted, every project's. */
  listCaptures(scope?: ProjectScope): Promise<Capture[]>;

  /** Starts recording the microphone in the chosen project. Rejects with a `VoiceCaptureError`. */
  startVoiceCapture(projectId?: string, language?: SpeechRecognitionLanguage, expectedMode?: SpeechRecognitionMode): Promise<void>;
  getVoiceRecognition(): Promise<VoiceRecognitionSettings>;
  setVoiceRecognitionMode(mode: SpeechRecognitionMode): Promise<VoiceRecognitionSettings>;
  checkSystemRecognition(language: SpeechRecognitionLanguage): Promise<SystemSpeechStatus>;
  downloadWhisperModel(): Promise<VoiceRecognitionSettings>;
  deleteWhisperModel(): Promise<VoiceRecognitionSettings>;
  getVoiceStatus(): Promise<VoiceCaptureStatus>;
  /**
   * Stops recording, transcribes the speech, and resolves with the persisted
   * `source: "voice"` capture, in `projectId` (the Inbox when omitted). The audio itself is never kept.
   */
  finishVoiceCapture(): Promise<Capture>;
  /** Discards an in-progress recording without transcribing it. */
  cancelVoiceCapture(): Promise<void>;
  /**
   * Transcribes again the recording the native layer kept after `finishVoiceCapture` failed with `stt_retryable`,
   * without recording again. Resolves with the persisted `source: "voice"` capture, and the audio is deleted.
   * Rejects with `stt_retryable` again (the recording is still kept, until its original deadline), with another
   * `VoiceCaptureError` (final: the audio is deleted), or `no_retained_recording` if there is nothing to retry.
   */
  retryVoiceTranscription(): Promise<Capture>;
  /** Deletes the recording kept for a retry. Never fails; there may be nothing to delete. */
  discardVoiceRecording(): Promise<void>;
  /** The microphone permission, read without asking. Never shows a system dialog. */
  getMicrophonePermission(): Promise<MicrophonePermissionState>;
  /** Opens this app's page in the system settings, where a permanently refused microphone can be allowed again. */
  openAppSettings(): Promise<void>;

  /**
   * Turns one persisted capture into structured knowledge objects, each pointing at the exact
   * text it came from. Distilling a capture twice returns the same objects; it never
   * duplicates them. Rejects with a `DistillationError`.
   */
  distillCapture(captureId: string): Promise<KnowledgeObject[]>;
  /**
   * Knowledge objects: newest distillation first, in reading order within one. With `scope.projectId`, only that
   * project's; omitted, every project's.
   */
  listKnowledgeObjects(scope?: ProjectScope): Promise<KnowledgeObject[]>;
  /**
   * Whether each capture is pending, running, succeeded (maybe with zero objects) or failed. Durable: a failed
   * attempt is still `failed` after the app restarts, and `distillCapture` is the retry. One read for all captures.
   */
  listOrganizationStates(scope?: ProjectScope): Promise<OrganizationState[]>;
  /**
   * Connection and revision counts (and last-changed time) for many objects in ONE request. `objectIds` omitted:
   * every object. At most `MAX_SUMMARY_IDS` ids.
   */
  getKnowledgeSummaries(objectIds?: string[], scope?: ProjectScope): Promise<KnowledgeSummary[]>;

  /**
   * Creates a user-authored relation between two existing knowledge objects. Id, timestamp and
   * `origin: "user"` are assigned by the native layer. A symmetric kind (related_to, contradicts,
   * duplicates) is stored once in canonical order, so the returned edge may have its ends swapped
   * relative to the input. Creating an edge that already exists returns it unchanged.
   * Rejects with a `RelationError`.
   */
  createRelation(input: CreateRelationInput): Promise<CognitiveRelation>;
  /** Every relation in the graph, oldest first. Never contains an edge whose object is missing. */
  listRelations(): Promise<CognitiveRelation[]>;
  /**
   * One-hop relations of an object, oldest first. A symmetric relation counts as both incoming and
   * outgoing for each of its objects. Rejects with a `RelationError` for an unknown object.
   */
  getObjectRelations(objectId: string, filter?: RelationFilter): Promise<CognitiveRelation[]>;
  /** The distinct objects one hop away through the matching relations. */
  getObjectNeighbors(objectId: string, filter?: RelationFilter): Promise<KnowledgeObject[]>;
  /**
   * Asks the cloud model to propose relations among a bounded set of recent knowledge objects (plus
   * `objectIds`, if given). Only proposals that pass deterministic validation are stored, all or
   * nothing, with `origin: "model"`. Resolves with the relations this call ADDED: an empty list is a
   * valid result, and calling again never duplicates edges. Rejects with a `RelationError`.
   *
   * PROJECT-LOCAL: the candidates are objects of ONE project only (`scope.projectId`, else the project the requested
   * objects share, else the Inbox). Relations across projects are never proposed by the model; manual and existing
   * cross-project relations are unaffected.
   */
  inferRelations(objectIds?: string[], scope?: ProjectScope): Promise<CognitiveRelation[]>;
  /**
   * Automatic Graph Integration (M04.7A) runs in the background after an object is created or its meaning changes. Calls
   * `listener` each time it ADDED or REMOVED a relation, so an open screen can re-read the graph. Returns the unsubscribe
   * function. Absent on clients that have no background integration (the preview); callers must tolerate that.
   */
  onGraphChanged?(listener: () => void): () => void;

  // --- Thought Lineage -------------------------------------------------------------------------------------
  // How ONE knowledge object evolved: a DAG of immutable revisions. Separate from Capture provenance (where the
  // object came from) and from the Cognitive Graph (how objects relate). All rejections are `LineageError`s.

  /** The whole history of an object (oldest first) and which revision is current. */
  getObjectLineage(objectId: string): Promise<ObjectLineage>;
  /** The revisions of an object, oldest first. */
  listRevisions(objectId: string): Promise<ThoughtRevision[]>;
  getRevision(revisionId: string): Promise<ThoughtRevision>;
  /** The direct parents of a revision (none for the initial one, two or more for a merge). */
  getRevisionParents(revisionId: string): Promise<ThoughtRevision[]>;
  /** The revisions continuing from this one. More than one means the history branches here. */
  getRevisionChildren(revisionId: string): Promise<ThoughtRevision[]>;
  /**
   * Edits an object: creates a new immutable revision whose parent is the current one, and makes it current. The
   * old revision is untouched. An edit that changes nothing is rejected. Edited text carries no Capture provenance.
   */
  updateKnowledgeObject(objectId: string, changes: RevisionChanges): Promise<ThoughtRevision>;
  /**
   * Creates a revision continuing from ANY revision of the object, including an old one, which makes a branch. It does
   * not become current unless `makeCurrent` is true.
   */
  createRevisionFrom(input: CreateRevisionInput): Promise<ThoughtRevision>;
  /**
   * Merges two or more revisions of one object into a new revision with all of them as parents. The caller supplies
   * the merged content; nothing is merged automatically. Not current unless `makeCurrent` is true.
   */
  mergeRevisions(input: MergeRevisionsInput): Promise<ThoughtRevision>;
  /** A deterministic word-level diff between two revisions of the same object. */
  diffRevisions(oldRevisionId: string, newRevisionId: string): Promise<RevisionDiff>;

  // --- Automatic Thought Evolution (review-first) -----------------------------------------------------------------------
  // Arthur may SUGGEST a new version of an idea when a new capture adds to, corrects or replaces it. A suggestion is stored and
  // changes nothing until the person approves it. Off by default. All rejections are `EvolutionError`s. No operation returns,
  // accepts back or logs a credential, and nothing here lets the UI write a revision directly.

  /** The saved setting, what is missing before it can run, and the exact explanations behind each permission. Never contains a key. */
  getEvolutionStatus(): Promise<EvolutionStatus>;
  /** ON needs every consent and credential (`not_ready` otherwise). OFF always works and stops new provider work at once. */
  setEvolutionEnabled(enabled: boolean): Promise<EvolutionStatus>;
  /**
   * One explicit, revocable permission. Granting must name the `disclosureVersion` the person was shown (`disclosure_outdated`
   * otherwise). Withdrawing stops future requests; it does not delete anything the provider may already hold.
   */
  setEvolutionConsent(kind: EvolutionConsentKind, granted: boolean, disclosureVersion?: string): Promise<EvolutionStatus>;

  /** Suggestions, oldest first. `states` omitted: every one, history included. Reading them is local and never needs the feature on. */
  listRevisionProposals(options?: { projectId?: string; states?: ProposalState[] }): Promise<RevisionProposal[]>;
  getRevisionProposal(proposalId: string): Promise<RevisionProposal>;
  /**
   * One decision on a suggestion, atomically: approve (as written), edit and approve (the person's own words), reject (dismisses the
   * suggestion only; the captured note stays), keep as a separate idea, defer, or reopen. Approving applies only to the exact text
   * the person read (`reviewedRevisionId`); if the idea changed since, it rejects with `stale` and nothing is written.
   */
  reviewRevisionProposal(input: ReviewProposalInput): Promise<ReviewOutcome>;
  /** Notes that are waiting for a decision, with or without a suggested text. Nothing is hidden by age. */
  listUnresolvedClaims(scope?: ProjectScope): Promise<UnresolvedClaim[]>;
  /** Keeps a waiting note as its own idea, defers it, or reopens it. No text is invented. */
  resolveUnresolvedClaim(input: ResolveClaimInput): Promise<ClaimOutcome>;
  /** Which revisions of an idea a person approved from a suggestion, and whether they changed the words. */
  listObjectApprovals(objectId: string): Promise<ApprovalInfo[]>;
  /**
   * Undo: adds a NEW revision that brings back an earlier text, pointing at both it and the text it replaces. History is never
   * rewritten. Rejects with `stale` if the idea changed since `expectedCurrentRevisionId`.
   */
  restoreRevision(objectId: string, targetRevisionId: string, expectedCurrentRevisionId: string): Promise<ThoughtRevision>;

  // --- Projects (Knowledge Spaces) --------------------------------------------------------------------------
  // A project is a domain boundary that owns Captures and KnowledgeObjects. There is always exactly one Inbox, which
  // cannot be archived or renamed. Projects are archived, never deleted. All rejections are `ProjectError`s.

  /** Open projects, the Inbox first. `includeArchived` adds archived ones. Counts come from one query. */
  listProjects(options?: { includeArchived?: boolean }): Promise<Project[]>;
  getProject(projectId: string): Promise<Project>;
  createProject(name: string, selection?: GraphEmbeddingSelection): Promise<Project>;
  listGraphEmbeddingOptions(): Promise<GraphEmbeddingOption[]>;
  getGraphEmbedding(projectId: string): Promise<ProjectEmbedding | null>;

  // --- Cognitive Graph runtime (CGv2 / CGv2.5) -------------------------------------------------------------
  // Typed access to the native graph analysis. Provider readiness arrives as typed capability fields on
  // `GraphProcessing`, never as credentials. Nothing here sends data to a provider without the explicit
  // consent flag on `startGraphAnalysis`.

  /** Whether this build has a native graph analysis runtime. False in the browser preview. */
  graphAnalysisAvailable(): boolean;
  getGraphPage(projectId: string, nodesAfter?: string | null, relationsAfter?: string | null): Promise<GraphPage>;
  getRelationHistory(projectId: string, relationId: string, before?: number): Promise<GraphRelation[]>;
  getGraphProcessing(projectId: string): Promise<Processing>;
  /** Saves (or, with an empty secret, removes) the Drex key. The key is never returned. */
  configureDrex(secret: string): Promise<void>;
  startGraphAnalysis(projectId: string, consent: boolean, authorizedMicrousd: number, languageProvider?: string, retryObject?: string): Promise<void>;
  cancelGraphAnalysis(projectId: string): Promise<void>;
  /** The CGv2.5 tiered view: Related, Possible and Agreed. Confirmed exists only after explicit user acceptance. */
  getTieredGraph(projectId: string): Promise<Cg25View>;
  /** Explicit user decision on a proposed relation: accept confirms it, reject removes it. */
  decideTieredRelation(projectId: string, relationId: string, accept: boolean): Promise<string>;
  initializeInboxGraph(selection: GraphEmbeddingSelection): Promise<ProjectEmbedding>;
  setGraphEmbeddingConsent(projectId: string, enabled: boolean): Promise<ProjectEmbedding>;
  renameProject(projectId: string, name: string): Promise<Project>;
  /** Archives a project (idempotent). Its data stays; it accepts nothing new. If it was active, the Inbox becomes active. */
  archiveProject(projectId: string): Promise<Project>;
  restoreProject(projectId: string): Promise<Project>;
  /**
   * Moves a Capture. Its content is untouched, and so are the objects already distilled from it: they stay where
   * they are. Objects distilled later inherit the new project.
   */
  moveCapture(captureId: string, projectId: string): Promise<Capture>;
  /** Moves one KnowledgeObject. Same identity; no revision, provenance or lineage change. */
  moveKnowledgeObject(objectId: string, projectId: string): Promise<KnowledgeObject>;
  /**
   * The active project, the default boundary of Home, Ideas, Connections and (later) recall. Persisted locally between
   * launches; the Inbox when none is stored or the stored one was archived or removed.
   */
  getActiveProject(): Promise<Project>;
  /** Rejects with `project_not_found` / `project_archived`. Resolves with the new active project. */
  setActiveProject(projectId: string): Promise<Project>;
  /** One project's graph: its objects, every relation touching them, and the far ends of cross-project relations. */
  getProjectGraph(projectId: string): Promise<ProjectGraph>;
  exportProjectMaster?(projectId: string): Promise<string>;
  nexusStudio?(projectId: string, request: NexusRequest): Promise<NexusStudioState>;
  /** Set up the local Sentry app's AI keys and models. Desktop only. */
  sentrySetup?(request: SentryRequest): Promise<SentryState>;

  // --- Cognitive Recall (Ask Arthur) -----------------------------------------------------------------------------------
  // A focused query -> result. Nothing is kept between questions.

  /**
   * Answers a question from the user's OWN knowledge, inside the ONE project named by `query.scope.projectId` (it is never
   * widened and never defaulted: the UI passes its active project). Retrieval, graph, lineage and provenance enrichment happen
   * natively and deterministically before an answer model writes anything; the model sees only that bounded evidence and has
   * no tools.
   *
   * Degradation RESOLVES with an `outcome`: `insufficient_evidence` (nothing relevant enough; no model call was made),
   * `retrieval_only` (evidence found, but no grounded answer could be produced), or `answered`. Only a request that cannot be
   * served at all rejects, with a `RecallError`. Evidence entries carry handles that the answer's paragraphs cite, whether they
   * are current or historical, the Project they belong to (and `externalProject`), the relation path that admitted them, and
   * provenance (the exact Capture span, and whether the text was edited since).
   */
  ask(query: CognitiveQuery): Promise<CognitiveAnswer>;

  /** Experimental Automatic Connections: the saved state (OFF by default). The native layer is the only source of truth. */
  getGraphIntegration(): Promise<GraphIntegrationStatus>;
  /**
   * What Automatic Connections (and the last "Find connections" run) actually did since Arthur started, as counts, stage names and error
   * codes: events announced and received, ideas and pairs considered, Stage A and Stage B calls and failures, claims proposed, rejected and
   * saved, and the first point where the path stopped producing connections (`diagnosis.code`). Never any text, answer or key.
   */
  getGraphIntegrationDiagnostics(): Promise<GraphDiagnostics>;
  /**
   * The user's explicit choice. ON lets new ideas and meaningful revisions be connected automatically (nothing existing is backfilled);
   * OFF stops scheduling and never deletes a relation. Rejects when the preference could not be saved; the saved state is then unchanged.
   */
  setGraphIntegrationEnabled(enabled: boolean): Promise<GraphIntegrationStatus>;

  /** The semantic-Recall setting (OFF by default) and what is stored locally. Never contains stored text or a key. */
  getSemanticRecallStatus(): Promise<SemanticRecallStatus>;
  /**
   * The user's explicit choice. ON lets Arthur send the text of ideas (and of questions) to the configured embedding provider and
   * keep the resulting vectors on this device. OFF takes effect for the very next question: no further embedding requests, and the
   * stored vectors are ignored (not deleted). Lexical Recall works either way.
   */
  setSemanticRecallEnabled(enabled: boolean): Promise<SemanticRecallStatus>;
  /** Deletes every locally stored vector. Knowledge itself is untouched. */
  purgeSemanticIndex(): Promise<SemanticRecallStatus>;

  /**
   * Provider setup. A credential belongs to a provider account and capabilities reference it. These are the ONLY credential
   * operations: there is deliberately no way to read a stored key back, and no payload carries one.
   */
  getAiConfig(): Promise<AiConfig>;
  /** Write-only. The secret is moved into secure storage and never returned; the resolved configuration contains no key. */
  setCredential(provider: AiProviderId, secret: string, contributorConsent?: boolean): Promise<AiConfig>;
  /** Selects a configured provider for text only. */
  selectLanguageProvider(provider: LanguageProviderId, contributorConsent?: boolean): Promise<AiConfig>;
  hasCredential(provider: AiProviderId): Promise<boolean>;
  /** Removes the provider's credential. Every capability bound to it becomes unavailable; local knowledge is untouched. */
  deleteCredential(provider: AiProviderId): Promise<AiConfig>;
  /** A bounded provider check that spends no tokens or audio. Resolves with an outcome; it never rejects for a bad key. */
  testProvider(capability: AiCapability): Promise<ProviderTestResult>;
  /** Records that first-run Setup was finished or skipped. Stores no secret and no consent. */
  completeSetup(): Promise<AiConfig>;
  setDefaultGraphEmbedding(selection: GraphEmbeddingSelection): Promise<AiConfig>;

  /**
   * Voice output (output only: nothing is spoken unless asked, and there is no voice dialogue). Reads `input.text` aloud with the configured voice through
   * the provider bound to text-to-speech. The audio never reaches the UI and is deleted as it plays; nothing is kept. Starting a
   * session stops any session already playing. Resolves as soon as the session is set up: progress and any failure (missing or
   * invalid credential, provider unreachable, unsupported voice, playback failure) are read from `getSpeechStatus`.
   * Rejects with `SpeechError` only for a request refused up front (empty text, an unknown voice or model).
   */
  speakText(input: SpeakInput): Promise<SpeechStart>;
  /** "Test voice": speaks one short fixed Arthur sentence. */
  testVoice(): Promise<SpeechStart>;
  /** Stops playback and any chunk still being fetched, and deletes the transient audio. Safe when nothing is playing. */
  stopSpeech(): Promise<void>;
  getSpeechStatus(): Promise<SpeechStatus>;
}
