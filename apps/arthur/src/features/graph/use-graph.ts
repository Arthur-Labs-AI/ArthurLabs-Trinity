import { useCallback, useEffect, useRef, useState } from "react";
import type { CognitiveRelation, CreateRelationInput, ExternalObject } from "@arthur/contracts";
import { cognitiveGraph, type Processing } from "../../client/cognitive-graph";
import { describeEmptyInference } from "./inference-message";
import { useArthurClient } from "../../hooks/use-arthur-client";
import { useProjects } from "../projects/projects-context";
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
  embedding: "Indexing claims…",
  discovering: "Finding candidate relationships…",
  classifying: "Classifying relationships…",
  escalating: "Reviewing uncertain classifications…",
  verifying: "Checking relationship evidence…",
  updating: "Updating the graph…",
};

function graphStatus(process: Processing): string {
  if (process.running) return translate(graphPhases[process.phase ?? ""] ?? "Graph analysis is running.");
  switch (process.phase) {
    case "completed": return translate("Graph analysis finished.");
    case "cancelled": return translate("Graph analysis cancelled.");
    case "paused": return translate("Graph analysis paused. Pending work and diagnostic results are stored.");
    default: return translate("Graph processing status is available in the native history.");
  }
}

async function inferCognitiveGraph(project: string, isCurrent: () => boolean, update: (message: string) => void, authorize: (message: string) => Promise<boolean>) {
  let process = await cognitiveGraph.processing(project);
  if (!isCurrent()) return;
  if (!process.running) {
    if (process.error === "graph_accounting_overrun") {
      throw new Error(translate("Graph analysis is blocked because provider usage exceeded its reservation."));
    }
    if (!process.embeddingReady) {
      throw new Error(translate("This project needs a supported embedding model and cloud consent."));
    }
    if (!process.openaiConfigured || !process.drexConfigured) {
      throw new Error(translate("Add OpenAI and Drex keys in Settings → AI & Voice to run graph analysis."));
    }
    if (process.remainingMicrousd < 120_000) {
      throw new Error(translate("The diagnostic graph budget is exhausted."));
    }
    const limit = (Math.min(process.maxRunMicrousd, process.remainingMicrousd) / 1_000_000).toFixed(2);
    if (!await authorize(translate(
      "Run diagnostic analysis for this project? OpenAI receives source text and claim context. Drex receives claim pairs and relevant context. The run may reserve up to USD {amount}.",
      { amount: limit },
    )) || !isCurrent()) return;
    await cognitiveGraph.start(project, true);
    process = await cognitiveGraph.processing(project);
  }
  while (process.running && isCurrent()) {
    update(graphStatus(process));
    await new Promise<void>((resolve) => window.setTimeout(resolve, 750));
    process = await cognitiveGraph.processing(project);
  }
  if (!isCurrent()) return;
  if (process.error) {
    throw new Error(translate(process.error === "graph_accounting_overrun"
      ? "Graph analysis is blocked because provider usage exceeded its reservation."
      : "Graph analysis failed. Processing details are stored in the native history."));
  }
  update(graphStatus(process));
}


export function useGraph(): GraphState {
  const client = useArthurClient();
  const { activeProjectId, dataVersion } = useProjects();
  const [status, setStatus] = useState<GraphState["status"]>("loading");
  const [relations, setRelations] = useState<CognitiveRelation[]>([]);
  const [externalObjects, setExternalObjects] = useState<ExternalObject[]>([]);
  const shownScope = useRef<string | null>(null);
  const [inferring, setInferring] = useState(false);
  const [creating, setCreating] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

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
      setRelations(loaded.relations);
      setExternalObjects(loaded.externalObjects);
      setStatus("ready");
      setError(null);
    } catch (failure) {
      setError(messageOf(failure));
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
        await inferCognitiveGraph(activeProjectId, isCurrent, setNotice, authorize);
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

  return { status, relations, externalObjects, inferring, creating, consent, notice, error, refresh, infer, create };
}
