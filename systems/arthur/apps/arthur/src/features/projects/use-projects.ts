import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { GraphEmbeddingSelection, ManualEdgeMoveConflict, Project } from "@arthur/contracts";
import { ProjectError } from "../../client/arthur-client";
import { useAiConfig } from "../setup/ai-config-context";
import { translate } from "../../i18n";
import { useArthurClient } from "../../hooks/use-arthur-client";

export interface ProjectsState {
  status: "loading" | "ready" | "error";
  /** Open projects: the Inbox first, then by name. */
  projects: Project[];
  /** Archived projects, kept so they can be restored. */
  archived: Project[];
  /** The active project, or `null` until the first answer. The ONE source of truth for scope: screens read it from here. */
  active: Project | null;
  activeProjectId: string | null;
  /**
   * Bumps whenever a move changed which project owns something, so every scoped list (captures, ideas, graph, summaries)
   * re-reads exactly what is stored instead of patching its own copy.
   */
  dataVersion: number;
  /**
   * An ARCHIVED project the user explicitly opened to read and ask about. It is never the active project (that invariant is
   * unchanged), so nothing can be captured into, created in, edited in or moved into it; it only supplies the scope of Ask Arthur.
   * Switching, creating, archiving or restoring any project ends it.
   */
  readOnlyProject: Project | null;
  /** Opens an archived project read-only. Resolves false when it is not (or no longer) archived. */
  openArchived: (projectId: string) => boolean;
  closeArchived: () => void;
  /** Last failure of a project operation. Safe to show. Cleared by the next successful operation. */
  error: string | null;
  moveConflicts: ManualEdgeMoveConflict[];
  clearError: () => void;
  /** Makes `projectId` the active project (persisted natively). Resolves true on success. */
  switchTo: (projectId: string) => Promise<boolean>;
  /** Creates a project and, by default, switches to it. Resolves the new project, or `null` on failure (see `error`). */
  create: (name: string, options?: { activate?: boolean; embedding?: GraphEmbeddingSelection }) => Promise<Project | null>;
  rename: (projectId: string, name: string) => Promise<boolean>;
  /** Archives a project. If it was active, the Inbox becomes active. */
  archive: (projectId: string) => Promise<boolean>;
  restore: (projectId: string) => Promise<boolean>;
  moveCapture: (captureId: string, projectId: string) => Promise<boolean>;
  moveObject: (objectId: string, projectId: string) => Promise<boolean>;
  /** Re-reads the project list (counts included), e.g. when a selector opens. */
  refresh: () => Promise<void>;
  /**
   * Re-reads everything the screens show (the project list and, through `dataVersion`, the captures, ideas, connections
   * and review). For data that changed without this screen doing it, for example items another device just synced in.
   */
  reloadAll: () => Promise<void>;
  /** The name of a project, from what is loaded. */
  nameOf: (projectId: string) => string | undefined;
}

const messageOf = (error: unknown): string => (error instanceof Error ? error.message : String(error));

export function useProjectsState(): ProjectsState {
  const client = useArthurClient();
  const namedProjects = useAiConfig().config?.defaultGraphEmbedding != null && client.kind !== "mobile";
  const [status, setStatus] = useState<ProjectsState["status"]>("loading");
  const [projects, setProjects] = useState<Project[]>([]);
  const [archived, setArchived] = useState<Project[]>([]);
  const [active, setActive] = useState<Project | null>(null);
  const [dataVersion, setDataVersion] = useState(0);
  const [readOnlyId, setReadOnlyId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [moveConflicts, setMoveConflicts] = useState<ManualEdgeMoveConflict[]>([]);
  const alive = useRef(true);

  useEffect(() => {
    alive.current = true;
    return () => {
      alive.current = false;
    };
  }, []);

  const read = useCallback(async () => {
    // Two bounded requests: every project with its counts (open ones are derived, in the same order), and the active one.
    const [all, current] = await Promise.all([client.listProjects({ includeArchived: true }), client.getActiveProject()]);
    if (!alive.current) return;
    const visible = !namedProjects ? all : all
      .filter((project) => !project.isInbox || project.captureCount > 0 || project.objectCount > 0)
      .map((project) => project.isInbox ? { ...project, name: translate("Previous captures") } : project);
    setProjects(visible.filter((project) => project.archivedAt === null));
    setArchived(visible.filter((project) => project.archivedAt !== null));
    setActive(visible.find((project) => project.id === current.id) ?? null);
    setStatus("ready");
  }, [client, namedProjects]);

  useEffect(() => {
    let cancelled = false;
    setStatus("loading");
    read().catch((failure: unknown) => {
      if (cancelled || !alive.current) return;
      setError(messageOf(failure));
      setStatus("error");
    });
    return () => {
      cancelled = true;
    };
  }, [read]);

  /** Runs one operation, then re-reads the truth. A failure is shown and changes nothing. */
  const run = useCallback(
    async (work: () => Promise<unknown>, options: { bump?: boolean } = {}): Promise<boolean> => {
      try {
        await work();
        setError(null);
        setMoveConflicts([]);
        await read();
        if (options.bump && alive.current) setDataVersion((version) => version + 1);
        return true;
      } catch (failure) {
        if (alive.current) {
          setError(messageOf(failure));
          setMoveConflicts(failure instanceof ProjectError ? failure.details?.relations ?? [] : []);
        }
        // A rejected operation may mean our picture is stale (e.g. the project was archived elsewhere): re-read quietly.
        void read().catch(() => undefined);
        return false;
      }
    },
    [read],
  );

  const switchTo = useCallback(
    (projectId: string) => {
      setReadOnlyId(null);
      return run(() => client.setActiveProject(projectId));
    },
    [client, run],
  );
  const create = useCallback(
    async (name: string, options?: { activate?: boolean; embedding?: GraphEmbeddingSelection }): Promise<Project | null> => {
      setReadOnlyId(null);
      let created: Project | null = null;
      const ok = await run(async () => {
        created = await client.createProject(name, options?.embedding);
        if (options?.activate !== false) await client.setActiveProject(created.id);
      });
      return ok ? created : null;
    },
    [client, run],
  );
  const rename = useCallback((projectId: string, name: string) => run(() => client.renameProject(projectId, name)), [client, run]);
  const archive = useCallback(
    (projectId: string) => {
      setReadOnlyId(null);
      return run(() => client.archiveProject(projectId));
    },
    [client, run],
  );
  const restore = useCallback(
    (projectId: string) => {
      setReadOnlyId(null);
      return run(() => client.restoreProject(projectId));
    },
    [client, run],
  );
  const openArchived = useCallback(
    (projectId: string): boolean => {
      if (!archived.some((project) => project.id === projectId)) return false;
      setReadOnlyId(projectId);
      return true;
    },
    [archived],
  );
  const closeArchived = useCallback(() => setReadOnlyId(null), []);
  const moveCapture = useCallback((captureId: string, projectId: string) => run(() => client.moveCapture(captureId, projectId), { bump: true }), [client, run]);
  const moveObject = useCallback((objectId: string, projectId: string) => run(() => client.moveKnowledgeObject(objectId, projectId), { bump: true }), [client, run]);
  const refresh = useCallback(async () => {
    try {
      await read();
    } catch {
      /* the list on screen stays; the next operation reports a real failure */
    }
  }, [read]);
  const reloadAll = useCallback(async () => {
    try {
      await read();
    } catch {
      /* the lists on screen stay; the next operation reports a real failure */
    }
    if (alive.current) setDataVersion((version) => version + 1);
  }, [read]);
  const clearError = useCallback(() => { setError(null); setMoveConflicts([]); }, []);

  const names = useMemo(() => new Map([...projects, ...archived].map((project) => [project.id, project.name])), [projects, archived]);
  const nameOf = useCallback((projectId: string) => names.get(projectId), [names]);

  const readOnlyProject = archived.find((project) => project.id === readOnlyId) ?? null;

  return { status, projects, archived, active, activeProjectId: active?.id ?? null, readOnlyProject, openArchived, closeArchived, dataVersion, error, moveConflicts, clearError, switchTo, create, rename, archive, restore, moveCapture, moveObject, refresh, reloadAll, nameOf };
}
