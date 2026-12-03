import { useArthurClient } from "../../hooks/use-arthur-client";
import { useState, type FormEvent } from "react";
import type { Project } from "@arthur/contracts";
import { Icon } from "../../components/icons";
import { useProjects } from "../projects/projects-context";
import { useAiConfig } from "../setup/ai-config-context";
import { GraphEmbeddingSetup } from "../projects/GraphEmbeddingSetup";
import { ManualMoveConflicts } from "../projects/MoveToProject";
import { MobileSheet } from "./MobileSheet";
import { useMobileNav } from "./mobile-nav";
import { useT, translate } from "../../i18n";

/**
 * The active project, in the top chrome next to Settings: "A.R.T.H.U.R ▾". It takes no slot in the bottom bar, and it is
 * the same state Marginalia Desktop reads (`useProjects`), not a copy of it.
 */
export function ProjectChip() {
  const { active } = useProjects();
  const { openProjectSheet } = useMobileNav();
  if (!active) return null;
  return (
    <button type="button" className="m-pchip" aria-haspopup="dialog" aria-label={translate("Project: {name}. Change project", { name: active.name })} onClick={openProjectSheet}>
      <span className={active.isInbox ? "m-pchip-name inbox" : "m-pchip-name"}>{active.name}</span>
      <span className="m-pchip-caret" aria-hidden="true">
        <Icon name="chev" small />
      </span>
    </button>
  );
}

type Draft = { kind: "new" } | { kind: "rename"; project: Project } | null;

/** Choose a project, create one, and (secondarily) rename, archive or restore. A sheet, so every target is touch-sized. */
export function ProjectSheet() {
  const t = useT();
  const captureOnly = useArthurClient().kind === "mobile";
  const { projects, archived, active, error, clearError, switchTo, create, rename, archive, restore, openArchived } = useProjects();
  const { closeProjectSheet, openAsk, openSettings } = useMobileNav();
  const hasDefaultEmbedding = Boolean(useAiConfig().config?.defaultGraphEmbedding);
  const [managing, setManaging] = useState<string | null>(null);
  const [draft, setDraft] = useState<Draft>(null);
  const [name, setName] = useState("");
  const [saving, setSaving] = useState(false);
  const [graphSetup, setGraphSetup] = useState(false);

  const startDraft = (next: Draft, initial: string) => {
    clearError();
    setDraft(next);
    setGraphSetup(false);
    setName(initial);
  };

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!draft || saving) return;
    if (draft.kind === "new") {
      if (!hasDefaultEmbedding) return;
      setSaving(true);
      try {
        if ((await create(name)) !== null) closeProjectSheet();
      } finally {
        setSaving(false);
      }
    } else if (await rename(draft.project.id, name)) {
      setDraft(null);
      setManaging(null);
    }
  }

  return (
    <MobileSheet label={translate("Projects")} onClose={closeProjectSheet}>
      <div className="m-sbody">
        <h2>{t("Projects")}</h2>
        <p className="m-sheet-note">{t("Home, Ideas and Connections show one project at a time. New captures go into it.")}</p>
        <ul className="m-plist" aria-label={t("Switch project")}>
          {projects.map((project) => (
            <li key={project.id} className="m-prow-wrap">
              <div className="m-prow-line">
                <button
                  type="button"
                  className="m-prow"
                  aria-current={project.id === active?.id ? "true" : undefined}
                  onClick={async () => {
                    if (project.id === active?.id || (await switchTo(project.id))) closeProjectSheet();
                  }}
                >
                  <span className="m-prow-name">{project.name}</span>
                  <span className="m-prow-count">
                    {project.objectCount} {project.objectCount === 1 ? translate("idea") : translate("ideas")}
                  </span>
                  {project.id === active?.id && <Icon name="check" small />}
                </button>
                {!project.isInbox && (
                  <button type="button" className="m-tlink" aria-expanded={managing === project.id} aria-label={translate("Manage {name}", { name: project.name })} onClick={() => { setManaging(managing === project.id ? null : project.id); setDraft(null); clearError(); }}>
                    {t("Manage")}
                  </button>
                )}
              </div>
              {managing === project.id && (
                <div className="m-pmanage">
                  {draft?.kind === "rename" && draft.project.id === project.id ? (
                    <form onSubmit={submit} aria-label={t("Rename project")}>
                      <label className="m-field">
                        <span>{t("New name")}</span>
                        <input value={name} maxLength={80} autoFocus onChange={(event) => setName(event.target.value)} autoComplete="off" />
                      </label>
                      <div className="m-sbar" style={{ padding: "12px 0 0", borderTop: 0 }}>
                        <button type="submit" className="m-pbtn sm" disabled={name.trim() === ""}>
                          {t("Rename")}
                        </button>
                        <button type="button" className="m-pbtn sm ghost" onClick={() => setDraft(null)}>
                          {t("Cancel")}
                        </button>
                      </div>
                    </form>
                  ) : (
                    <div className="m-sbar" style={{ padding: 0, borderTop: 0 }}>
                      <button type="button" className="m-pbtn sm" onClick={() => startDraft({ kind: "rename", project }, project.name)}>
                        {t("Rename")}
                      </button>
                      <button type="button" className="m-pbtn sm ghost" onClick={async () => { if (await archive(project.id)) setManaging(null); }}>
                        {t("Archive")}
                      </button>
                    </div>
                  )}
                </div>
              )}
            </li>
          ))}
        </ul>

        {graphSetup && active && (
          <GraphEmbeddingSetup key={active.id} project={active} onClose={() => setGraphSetup(false)} />
        )}
        {!captureOnly && !graphSetup && (draft?.kind === "new" ? (
          <form onSubmit={submit} aria-label={t("New project")}>
            <label className="m-field">
              <span>{t("Project name")}</span>
              <input value={name} maxLength={80} autoFocus onChange={(event) => setName(event.target.value)} autoComplete="off" />
            </label>
            {!hasDefaultEmbedding && (
              <button type="button" className="m-pbtn ghost" onClick={() => { closeProjectSheet(); openSettings(); }}>
                {t("Choose the default embedding model in Settings")}
              </button>
            )}
            <div className="m-sbar" style={{ padding: "12px 0 0", borderTop: 0 }}>
              <button type="submit" className="m-pbtn" disabled={name.trim() === "" || !hasDefaultEmbedding || saving}>
                {t("Create")}
              </button>
              <button type="button" className="m-pbtn ghost" onClick={() => setDraft(null)}>
                {t("Cancel")}
              </button>
            </div>
          </form>
        ) : (
          <div className="m-sbar">
            <button type="button" className="m-pbtn m-pnew" onClick={() => { setManaging(null); startDraft({ kind: "new" }, ""); }}>
              <Icon name="plus" small />
              {t("New project")}
            </button>
            {active && <button type="button" className="m-pbtn sm ghost" onClick={() => { clearError(); setManaging(null); setDraft(null); setGraphSetup(true); }}>
              {t("Graph setup")}
            </button>}
          </div>
        ))}

        {captureOnly && <p className="m-sheet-note">{t("Create and configure projects on your computer. Capture into the Inbox or a synced project here.")}</p>}
        {archived.length > 0 && (
          <>
            <h3 className="m-sec-t">
              {t("Archived")}<span className="m-n">{archived.length}</span>
            </h3>
            <ul className="m-plist" aria-label={t("Archived projects")}>
              {archived.map((project) => (
                <li key={project.id} className="m-prow-line">
                  <span className="m-prow archived">
                    <span className="m-prow-name">{project.name}</span>
                  </span>
                  {!captureOnly && <button
                    type="button"
                    className="m-tlink"
                    aria-label={translate("Open {name} read-only", { name: project.name })}
                    onClick={() => {
                      if (openArchived(project.id)) {
                        closeProjectSheet();
                        openAsk();
                      }
                    }}
                  >
                    {t("Open read-only")}
                  </button>}
                  <button type="button" className="m-tlink" aria-label={translate("Restore {name}", { name: project.name })} onClick={() => void restore(project.id)}>
                    {t("Restore")}
                  </button>
                </li>
              ))}
            </ul>
          </>
        )}
        {error && (
          <p role="alert" className="m-note-block err" style={{ margin: "14px 0 0" }}>
            {error}
          </p>
        )}
      </div>
    </MobileSheet>
  );
}

/** Where an idea lives, and a touch-sized way to move it. Moving changes the project and nothing about the idea. */
export function MoveSheet({ subject, currentProjectId, onMove, onClose }: { subject: string; currentProjectId: string; onMove: (projectId: string) => Promise<boolean>; onClose: () => void }) {
  const t = useT();
  const { projects, error } = useProjects();
  const [busy, setBusy] = useState(false);
  return (
    <MobileSheet label={translate("Move to project")} onClose={onClose}>
      <div className="m-sbody">
        <h2>{t("Move to project")}</h2>
        <p className="m-sheet-note">“{subject}{t("” keeps its words, its source and its history. Only its project changes.")}</p>
        <ul className="m-plist" aria-label={t("Projects")}>
          {projects
            .filter((project) => project.id !== currentProjectId)
            .map((project) => (
              <li key={project.id} className="m-prow-wrap">
                <button
                  type="button"
                  className="m-prow"
                  disabled={busy}
                  onClick={async () => {
                    setBusy(true);
                    const moved = await onMove(project.id);
                    setBusy(false);
                    if (moved) onClose();
                  }}
                >
                  <span className="m-prow-name">{project.name}</span>
                  <span className="m-prow-count">
                    {project.objectCount} {project.objectCount === 1 ? translate("idea") : translate("ideas")}
                  </span>
                </button>
              </li>
            ))}
        </ul>
        {error && (
          <p role="alert" className="m-note-block err" style={{ margin: "14px 0 0" }}>
            {error}
          </p>
        )}
        <ManualMoveConflicts />
      </div>
    </MobileSheet>
  );
}
