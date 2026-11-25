import { useCallback, useEffect, useRef, useState } from "react";
import type { CognitiveRelation, CreateRelationInput, ExternalObject } from "@arthur/contracts";
import { cognitiveGraph, type Processing } from "../../client/cognitive-graph";
import { describeEmptyInference } from "./inference-message";
import { useArthurClient } from "../../hooks/use-arthur-client";
import { useProjects } from "../projects/projects-context";
import { useKnowledge } from "../knowledge/knowledge-context";
import { translate } from "../../i18n";

export interface GraphState {
  status: "loading" | "ready" | "error";
  /**
   * Oldest first. The ACTIVE project's graph projection: relations between its own ideas, plus those that cross to another
   * project (whose far end is in `externalObjects`). Nothing else from other projects.
   */
  relations: CognitiveRelation[];
  /** The far ends of the cross-project relations, each with the project it belongs to. Never the rest of that project. */
  externalObjects: ExternalObject[];
  inferring: boolean;
  creating: boolean;
  processing: Processing | null;
  cancelAnalysis: () => Promise<void>;
  consent: { message: string; answer: (approved: boolean) => void } | null;
  /** A non-error outcome worth telling the user, e.g. how many relations an inference run added. */
  notice: string | null;
  error: string | null;
  refresh: () => Promise<void>;
  /** Asks the model to propose connections; `objectIds` widens the candidate set to include those objects. */
  infer: (objectIds?: string[]) => Promise<void>;
  /** Resolves true when the relation was stored. */
  create: (input: CreateRelationInput) => Promise<boolean>;
}

const messageOf = (error: unknown): string => (error instanceof Error ? error.message : String(error));

const graphPhases: Record<string, string> = {
  queued: "Graph analysis queued.",
  extracting: "Extracting claims…",
  segmenting: "Segmenting ideas into source sentences…",
  reasoning: "Reading idea pairs with the evidence reasoner…",
  embedding: "Generating claim embeddings…",
  discovering: "Finding candidate relationships…",
  classifying: "Classifying with Drex System One…",
  escalating: "Reviewing uncertain classifications with Luna System Two…",
  verifying: "Checking relationship evidence with blinded P4…",
  cancelling: "Stopping after the current safe checkpoint…",
  waiting_to_retry: "Waiting to retry pending sources…",
  updating: "Updating the graph…",
};

export function graphStatus(process: Processing): string {
  if (process.error === "graph_accounting_overrun") {
    return translate("Graph analysis is blocked because provider usage exceeded its reservation.");
  }
  if (process.error === "graph_diagnostic_budget_exhausted") {
    return translate("Graph analysis stopped at its spending limit. Saved relationships are available.");
  }
  if (process.error === "graph_credentials_rejected") {
    if (process.languageProvider === "opencode") return translate("A graph provider rejected its credentials. Check OpenCode Go, OpenAI and Drex keys in Settings → AI & Voice before resuming.");
    return translate("A graph provider rejected its credentials. Check OpenAI and Drex keys in Settings → AI & Voice before resuming.");
  }
  if (process.error === "graph_opencode_throttled") {
    return translate("OpenCode Go rejected the request. Check the workspace’s usage and model access.");
  }
  if (process.error === "graph_provider_changed") {
    return translate("The text provider changed. Start Connect All again to review the new provider disclosure.");
  }
  if (process.error === "graph_openai_quota") {
    return translate("OpenAI denied the request because of an API quota or spending limit. Check the project’s API billing and limits before running again.");
  }
  if (process.error === "graph_openai_rate_limit") {
    return translate("OpenAI reached its API rate limit. Graph analysis stopped and saved the remaining queue.");
  }
  if (process.error === "graph_openai_throttled") {
    return translate("OpenAI returned HTTP 429. Check the project’s API quota and rate limits before running again.");
  }

  if (process.error === "graph_opencode_quota") return translate("OpenCode Go denied the request because of an account quota or usage limit. The remaining queue is saved.");
  if (process.error === "graph_opencode_rate_limit") return translate("OpenCode Go reached a provider usage or rate limit. The remaining queue is saved.");
  if (process.error === "graph_opencode_request_rejected") return translate("OpenCode Go rejected the model request. Native diagnostics preserve the response category and remaining queue.");
  if (process.error) return translate("Graph analysis failed. Processing details are stored in the native history.");
  if (process.running && process.languageProvider === "opencode" && process.phase === "escalating")
    return translate("Reviewing uncertain classifications with Muse System Two…");
  if (process.running) return translate(graphPhases[process.phase ?? ""] ?? "Graph analysis is running.");
  switch (process.phase) {
    case "interrupted": return translate("The previous analysis was interrupted. Connect All can resume the saved queue.");
    case "completed": return translate("Graph analysis finished.");
    case "cancelled": return translate("Graph analysis cancelled.");
    case "paused": return translate(process.progress && process.progress.dirty_sources === 0
      && process.progress.incomplete_sources > 0
      && process.progress.incomplete_sources === process.progress.review_only_sources
      ? "Analysis finished with suggestions awaiting review."
      : "Graph analysis ended with incomplete sources.");
    default: return translate("Graph processing status is available in the native history.");
  }
}

async function inferCognitiveGraph(project: string, isCurrent: () => boolean, update: (message: string) => void, authorize: (message: string) => Promise<boolean>, observe: (process: Processing) => void) {
  let process = await cognitiveGraph.processing(project);
  if (!isCurrent()) return;
  observe(process);
  if (!process.running) {
    const muse = process.languageProvider === "opencode";
    if (process.error === "graph_accounting_overrun") {
      throw new Error(translate("Graph analysis is blocked because provider usage exceeded its reservation."));
    }
    if (!process.openaiConfigured || !process.drexConfigured || process.languageProviderConfigured === false) {
      throw new Error(translate(muse ? "Graph analysis needs OpenCode Go, OpenAI embeddings, and Drex keys in Settings → AI & Voice." : "Add OpenAI and Drex keys in Settings → AI & Voice to run graph analysis."));
    }
    if (!process.embeddingReady) {
      return;
    }
    if (!process.providerChanged && process.progress?.can_resume === false) {
      update(translate(process.progress.incomplete_sources > (process.progress.review_only_sources ?? 0)
        ? "No work can be retried for these source revisions."
        : "All current sources have been processed."));
      return;
    }
    const authorizedMicrousd = process.remainingMicrousd;
    if (!process.budgetUnlimited && authorizedMicrousd < process.reservationStepMicrousd) {
      throw new Error(translate("The diagnostic graph budget is exhausted."));
    }
    const money = (microusd: number) => new Intl.NumberFormat("en", {
      minimumFractionDigits: 2,
      maximumFractionDigits: 6,
      useGrouping: false,
    }).format(microusd / 1_000_000);
    if (!await authorize(translate(
      process.budgetUnlimited ? muse ? "Analyze all eligible ideas using Muse Spark 1.3 Contributor through OpenCode Go? OpenCode receives source text and claim context, and Meta may train on submitted content and outputs. OpenAI receives text for embeddings. Drex receives claim pairs and relevant context. This project has no total monetary ceiling. Durable request reservations and usage accounting remain active, and processing continues automatically until the eligible queue finishes or an error requires attention."
        : "Analyze all eligible ideas in this project? OpenAI receives source text and claim context. Drex receives claim pairs and relevant context. This project has no total monetary ceiling. Durable request reservations and usage accounting remain active, and processing continues automatically until the eligible queue finishes or an error requires attention."
      : muse ? "Analyze all eligible ideas using Muse Spark 1.3 Contributor through OpenCode Go? OpenCode receives source text and claim context, and Meta may train on submitted content and outputs. OpenAI receives text for embeddings. Drex receives claim pairs and relevant context. Batches run automatically up to USD {batch} per batch and USD {amount} total."
        : "Analyze all eligible ideas in this project? OpenAI receives source text and claim context. Drex receives claim pairs and relevant context. Processing continues automatically in batches of up to USD {batch}, with a total spending limit of USD {amount}.",
      { amount: money(authorizedMicrousd), batch: money(Math.min(authorizedMicrousd, process.maxBatchMicrousd)) },
    )) || !isCurrent()) return;
    await cognitiveGraph.start(project, true, authorizedMicrousd, process.languageProvider);
    process = await cognitiveGraph.processing(project);
  }
  while (process.running && isCurrent()) {
    observe(process);
    update(graphStatus(process));
    await new Promise<void>((resolve) => window.setTimeout(resolve, 750));
    process = await cognitiveGraph.processing(project);
  }
  if (!isCurrent()) return;
  observe(process);
  if (process.error) throw new Error(graphStatus(process));
  update(graphStatus(process));
}


export function useGraph(): GraphState {
  const client = useArthurClient();
  const { activeProjectId, dataVersion } = useProjects();
  const { objects } = useKnowledge();
  const [status, setStatus] = useState<GraphState["status"]>("loading");
  const [relations, setRelations] = useState<CognitiveRelation[]>([]);
  const [externalObjects, setExternalObjects] = useState<ExternalObject[]>([]);
  const shownScope = useRef<string | null>(null);
  const [inferring, setInferring] = useState(false);
  const [creating, setCreating] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const [nativeRun, setNativeRun] = useState<{ project: string; value: Processing }>();
  const processing = nativeRun?.project === activeProjectId ? nativeRun.value : null;
  useEffect(() => {
    if (!activeProjectId || client.kind === "preview" || !cognitiveGraph.available() || inferring) return;
    let active = true;
    let timer: number | undefined;
    const read = async () => {
      try {
        if (!await client.getGraphEmbedding(activeProjectId)) return;
        if (!active) return;
        const value = await cognitiveGraph.processing(activeProjectId);
        if (!active) return;
        setNativeRun({ project: activeProjectId, value });
        if (value.running) timer = window.setTimeout(() => void read(), 750);
      } catch {
        if (active) setNativeRun(undefined);
      }
    };
    void read();
    return () => { active = false; window.clearTimeout(timer); };
  }, [activeProjectId, client, dataVersion, inferring, objects]);

  const cancelAnalysis = useCallback(async () => {
    if (!activeProjectId || !processing?.running) return;
    try {
      await cognitiveGraph.cancel(activeProjectId);
    } catch (failure) {
      if (shownScope.current === activeProjectId) setError(messageOf(failure));
    }
  }, [activeProjectId, processing?.running]);

  const [consent, setConsent] = useState<GraphState["consent"]>(null);
  const consentAnswer = useRef<((allowed: boolean) => void) | null>(null);
  const authorize = useCallback((message: string) => new Promise<boolean>((resolve) => {
    const answer = (allowed: boolean) => {
      if (consentAnswer.current !== answer) return;
      consentAnswer.current = null;
      setConsent(null);
      resolve(allowed);
    };
    consentAnswer.current = answer;
    setConsent({ message, answer });
  }), []);
  useEffect(() => () => consentAnswer.current?.(false), [activeProjectId]);

  useEffect(() => {
    if (activeProjectId === null) return;
    let cancelled = false;
    if (shownScope.current !== activeProjectId) {
      shownScope.current = activeProjectId;
      setRelations([]);
      setExternalObjects([]);
      setNotice(null);
      setError(null);
    }
    setStatus("loading");
    client.getProjectGraph(activeProjectId).then(
      (loaded) => {
        if (cancelled) return;
        setRelations(loaded.relations);
        setExternalObjects(loaded.externalObjects);
        setStatus("ready");
      },
      (failure: unknown) => {
        if (cancelled) return;
        setError(messageOf(failure));
        setStatus("error");
      },
    );
    return () => {
      cancelled = true;
    };
  }, [client, activeProjectId, dataVersion]);

  /** Re-reads from the store, so what is shown is exactly what is persisted. */
  const refresh = useCallback(async () => {
    if (activeProjectId === null) return;
    try {
      const loaded = await client.getProjectGraph(activeProjectId);
      if (shownScope.current !== activeProjectId) return;
      setRelations(loaded.relations);
      setExternalObjects(loaded.externalObjects);
      setStatus("ready");
      setError(null);
    } catch (failure) {
      if (shownScope.current === activeProjectId) setError(messageOf(failure));
    }
  }, [client, activeProjectId]);

  // Background integration may add or remove relations while this screen is open: re-read what is persisted.
  useEffect(() => {
    if (!client.onGraphChanged) return;
    return client.onGraphChanged(() => void refresh());
  }, [client, refresh]);

  const infer = useCallback(async (objectIds?: string[]) => {
    if (inferring) return;
    setInferring(true);
    setError(null);
    setNotice(null);
    try {
      if (activeProjectId && cognitiveGraph.available() && await client.getGraphEmbedding(activeProjectId)) {
        const isCurrent = () => shownScope.current === activeProjectId;
        await inferCognitiveGraph(activeProjectId, isCurrent, setNotice, authorize, (value) => setNativeRun({ project: activeProjectId, value }));
        if (isCurrent()) await refresh();
        return;
      }
      const added = await client.inferRelations(objectIds, activeProjectId === null ? undefined : { projectId: activeProjectId });
      if (added.length === 0) {
        // Say WHY nothing was added: too few ideas, nothing proposed, everything rejected, or already connected.
        const manual = await client.getGraphIntegrationDiagnostics().then((d) => d.lastManual, () => null);
        setNotice(describeEmptyInference(manual));
      } else {
        setNotice(added.length === 1 ? translate("Added 1 connection.") : translate("Added {length} connections.", { length: added.length }));
      }
      await refresh();
    } catch (failure) {
      if (shownScope.current === activeProjectId) setError(messageOf(failure));
    } finally {
      setInferring(false);
    }
  }, [client, inferring, refresh, activeProjectId, authorize]);

  const create = useCallback(
    async (input: CreateRelationInput) => {
      if (creating) return false;
      setCreating(true);
      setError(null);
      setNotice(null);
      try {
        await client.createRelation(input);
        setNotice(translate("Connection saved."));
        await refresh();
        return true;
      } catch (failure) {
        setError(messageOf(failure));
        return false;
      } finally {
        setCreating(false);
      }
    },
    [client, creating, refresh],
  );

  return { status, relations, externalObjects, inferring, creating, processing, cancelAnalysis, consent, notice, error, refresh, infer, create };
}
