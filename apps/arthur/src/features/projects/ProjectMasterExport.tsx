import { useState } from "react";
import { capabilityStatus } from "@arthur/contracts";
import { useArthurClient } from "../../hooks/use-arthur-client";
import { useAiConfig } from "../setup/ai-config-context";

type ExportState =
  | { status: "idle" | "running" }
  | { status: "saved"; path: string }
  | { status: "failed"; message: string };

export function ProjectMasterExport({ projectId, projectName }: { projectId: string; projectName: string }) {
  const { exportProjectMaster } = useArthurClient();
  const { config } = useAiConfig();
  const provider = capabilityStatus(config, "llm")?.providerName ?? "the cloud AI provider";
  const [state, setState] = useState<ExportState>({ status: "idle" });

  if (!exportProjectMaster) return null;

  async function generate() {
    if (!exportProjectMaster || state.status === "running") return;
    setState({ status: "running" });
    try {
      const path = await exportProjectMaster(projectId);
      setState({ status: "saved", path });
    } catch (error) {
      setState({ status: "failed", message: error instanceof Error ? error.message : "Couldn't generate the master document." });
    }
  }

  return (
    <section className="project-master-export" aria-labelledby="project-master-heading">
      <div className="h2">
        <h2 id="project-master-heading">Project master document</h2>
      </div>
      <p className="note">
        Send {projectName}’s captures, ideas, revision history and connections within the project to {provider} for synthesis.
        Arthur saves the Markdown file to Downloads.
      </p>
      <button type="button" className="btn" disabled={state.status === "running"} onClick={() => void generate()}>
        {state.status === "running" ? "Generating master document…" : "Generate master Markdown"}
      </button>
      {state.status === "saved" && <p className="note" role="status">Saved to <code>{state.path}</code></p>}
      {state.status === "failed" && <p role="alert">{state.message}</p>}
    </section>
  );
}
