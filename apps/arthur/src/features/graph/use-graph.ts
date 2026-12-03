import { useCallback, useEffect, useRef, useState } from "react";
import type { CognitiveRelation, CreateRelationInput, ExternalObject, Processing } from "@arthur/contracts";
import type { ArthurClient } from "../../client/arthur-client";
import { describeEmptyInference } from "./inference-message";
import { useArthurClient } from "../../hooks/use-arthur-client";
import { useProjects } from "../projects/projects-context";
import { useKnowledge } from "../knowledge/knowledge-context";
import { translate } from "../../i18n";
import { graphConsentMessage, graphKeysNeededMessage, graphStatusMessage } from "../../i18n/graph-analysis-text";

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

export const graphStatus = graphStatusMessage;

async function inferCognitiveGraph(client: ArthurClient, project: string, isCurrent: () => boolean, update: (message: string) => void, authorize: (message: string) => Promise<boolean>, observe: (process: Processing) => void) {
  let process = await client.getGraphProcessing(project);
  if (!isCurrent()) return;
  observe(process);
  if (!process.running) {
    if (process.error === "graph_accounting_overrun") {
      throw new Error(translate("Graph analysis is blocked because provider usage exceeded its reservation."));
    }
    if (process.credentialsMissing) {
      throw new Error(graphKeysNeededMessage(process));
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
    if (!await authorize(graphConsentMessage(process, authorizedMicrousd)) || !isCurrent()) return;
    try {
      await client.startGraphAnalysis(project, true, authorizedMicrousd, process.languageProvider);
    } catch (error) {
      if (messageOf(error) === "graph_local_embedding_unavailable") {
        throw new Error(translate("Local embeddings are unavailable. Check the model in Graph setup."));
      }
      throw error;
    }
    process = await client.getGraphProcessing(project);
  }
  while (process.running && isCurrent()) {
    observe(process);
    update(graphStatus(process));
    await new Promise<void>((resolve) => window.setTimeout(resolve, 750));
    process = await client.getGraphProcessing(project);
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
    if (!activeProjectId || client.kind === "preview" || !client.graphAnalysisAvailable() || inferring) return;
    let active = true;
    let timer: number | undefined;
    const read = async () => {
      try {
        if (!await client.getGraphEmbedding(activeProjectId)) return;
        if (!active) return;
        const value = await client.getGraphProcessing(activeProjectId);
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
      await client.cancelGraphAnalysis(activeProjectId);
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
    // Phones view connections; asking a model for new ones happens on the computer.
    if (client.kind === "mobile" || inferring) return;
    setInferring(true);
    setError(null);
    setNotice(null);
    try {
      if (activeProjectId && client.graphAnalysisAvailable() && await client.getGraphEmbedding(activeProjectId)) {
        const isCurrent = () => shownScope.current === activeProjectId;
        await inferCognitiveGraph(client, activeProjectId, isCurrent, setNotice, authorize, (value) => setNativeRun({ project: activeProjectId, value }));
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
