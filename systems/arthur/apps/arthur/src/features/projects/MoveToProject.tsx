import { useState, type FormEvent } from "react";
import type { Project } from "@arthur/contracts";
import { useProjects } from "./projects-context";
import { useT, translate } from "../../i18n";

/**
 * "In Nexus · Move…": where an idea lives, and a quiet way to put it somewhere else. Moving changes which project owns
 * the idea and nothing about it: same words, same source, same history.
 */
export function MoveToProject({ currentProjectId, subject, onMove }: { currentProjectId: string; subject: string; onMove: (projectId: string) => Promise<boolean> }) {
  const t = useT();
  const { projects, nameOf, error, clearError } = useProjects();
  const targets: Project[] = projects.filter((project) => project.id !== currentProjectId);
  const [moving, setMoving] = useState(false);
  const [target, setTarget] = useState("");
  const [busy, setBusy] = useState(false);
  const chosen = targets.some((project) => project.id === target) ? target : (targets[0]?.id ?? "");

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (chosen === "" || busy) return;
    setBusy(true);
    try {
      await onMove(chosen);
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="move">
      <p className="move-line">
        {t("In")} <b>{nameOf(currentProjectId) ?? translate("this project")}</b>
        {targets.length > 0 && !moving && (
          <>
            {" · "}
            <button type="button" className="link" onClick={() => { clearError(); setMoving(true); }} aria-label={translate("Move {subject} to another project", { subject: subject })}>
              {t("Move…")}
            </button>
          </>
        )}
      </p>
      {moving && (
        <form className="move-form" onSubmit={submit} aria-label={t("Move to another project")}>
          <label className="field">
            {t("Move to")}
            <select value={chosen} onChange={(event) => setTarget(event.target.value)}>
              {targets.map((project) => (
                <option key={project.id} value={project.id}>
                  {project.name}
                </option>
              ))}
            </select>
          </label>
          <div className="move-actions">
            <button type="submit" className="btn" disabled={chosen === "" || busy}>
              {busy ? translate("Moving…") : translate("Move")}
            </button>
            <button type="button" className="btn ghost" onClick={() => setMoving(false)}>
              {t("Cancel")}
            </button>
          </div>
          <p className="note">{t("Its words, source and history stay exactly as they are.")}</p>
          {error && (
            <p role="alert" className="alert">
              {error}
            </p>
          )}
          <ManualMoveConflicts />
        </form>
      )}
    </div>
  );
}


export function ManualMoveConflicts() {
  const { moveConflicts, nameOf } = useProjects();
  if (!moveConflicts.length) return null;
  return (
    <ul aria-label={translate("Manual relations that block this move")}>
      {moveConflicts.map((relation) => (
        <li key={relation.relationId}>
          {translate("{kind} with {idea} in {project}", {
            kind: relation.kind, idea: relation.otherTitle, project: nameOf(relation.otherProjectId) ?? relation.otherProjectId,
          })}
        </li>
      ))}
    </ul>
  );
}
