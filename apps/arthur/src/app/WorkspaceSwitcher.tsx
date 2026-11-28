import { useEffect, useId, useRef, useState } from "react";
import { Icon, Mark, type IconName } from "../components/icons";
import { useArthurClient } from "../hooks/use-arthur-client";
import { msg, translate, useT } from "../i18n";
import { useNavigation, type WorkspaceMode } from "./navigation";
import "./workspace.css";

const MODES: Record<WorkspaceMode, { name: string; description: string; icon: IconName }> = {
  knowledge: { name: msg("Arthur Studio"), description: msg("Capture and connect ideas"), icon: "ideas" },
  trinity: { name: msg("Arthur Trinity"), description: msg("Build, review, and deliver"), icon: "connections" },
};

export function WorkspaceSwitcher() {
  const t = useT();
  const { mode, switchMode } = useNavigation();
  const { nexusStudio } = useArthurClient();
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const optionsId = useId();

  useEffect(() => {
    if (!open) return;
    function dismissOutside(event: PointerEvent) {
      if (event.target instanceof Node && !root.current?.contains(event.target)) setOpen(false);
    }
    document.addEventListener("pointerdown", dismissOutside);
    return () => document.removeEventListener("pointerdown", dismissOutside);
  }, [open]);

  if (!nexusStudio) {
    return <div className="brand"><Mark /><b>{t("Arthur Studio")}</b></div>;
  }

  function close() {
    setOpen(false);
    trigger.current?.focus();
  }

  return (
    <div className="workspace-switcher" ref={root}
      onBlur={(event) => { if (!event.currentTarget.contains(event.relatedTarget)) setOpen(false); }}
      onKeyDown={(event) => {
        if (open && event.key === "Escape") {
          event.stopPropagation();
          close();
        }
      }}>
      <button type="button" className="workspace-trigger" ref={trigger}
        aria-expanded={open} aria-controls={optionsId}
        onClick={() => setOpen((current) => !current)}>
        <Mark size={22} />
        <b>{translate(MODES[mode].name)}</b>
        <span className="workspace-caret"><Icon name="chev" small /></span>
      </button>
      <div className="workspace-options" id={optionsId} role="group" aria-label={t("Switch workspace")} hidden={!open}>
        {(["knowledge", "trinity"] as const).map((option) => {
          const { name, description, icon } = MODES[option];
          return <button type="button" key={option} className="workspace-option" aria-pressed={option === mode}
            onClick={() => { switchMode(option); close(); }}>
            <span className="workspace-option-icon"><Icon name={icon} /></span>
            <span className="workspace-option-text">
              <strong>{translate(name)}</strong>
              <small>{translate(description)}</small>
            </span>
            {option === mode && <Icon name="check" small />}
          </button>;
        })}
      </div>
    </div>
  );
}
