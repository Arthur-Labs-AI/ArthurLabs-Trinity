import { useNavigation } from "../../app/navigation";
import { useState } from "react";
import { capabilityStatus } from "@arthur/contracts";
import { useArthurClient } from "../../hooks/use-arthur-client";
import { useAiConfig } from "../setup/ai-config-context";
import { useT, translate } from "../../i18n";

type ExportState =
  | { status: "idle" | "running" }
  | { status: "saved"; path: string }
  | { status: "failed"; message: string };

export function ProjectMasterExport({ projectId, projectName }: { projectId: string; projectName: string }) {
  const t = useT();
  const { exportProjectMaster, nexusStudio } = useArthurClient();
  const { go } = useNavigation();
  const { config } = useAiConfig();
  const provider = capabilityStatus(config, "llm")?.providerName ?? translate("the cloud AI provider");
  const [state, setState] = useState<ExportState>({ status: "idle" });

  if (!exportProjectMaster) return null;

  async function generate() {
    if (!exportProjectMaster || state.status === "running") return;
    setState({ status: "running" });
    try {
      const path = await exportProjectMaster(projectId);
      setState({ status: "saved", path });
    } catch (error) {
      setState({ status: "failed", message: error instanceof Error ? error.message : translate("Couldn't generate the master document.") });
    }
  }

  return (
    <section className="project-master-export" aria-labelledby="project-master-heading">
      <div className="h2">
        <h2 id="project-master-heading">{t("Project master document")}</h2>
      </div>
      <p className="note">
        {t("Send")} {projectName}{t("’s captures, ideas, revision history and connections within the project to")} {provider} {t("for synthesis. Arthur saves the Markdown file to Downloads.")}
      </p>
      <p className="note">
        {t("The file is a build brief with numbered requirements and acceptance checks that Arthur Trinity can work from. It is written in English; your own names and terms stay as you wrote them. If the first draft fails Arthur's checks, it asks the AI once more.")}
      </p>
      <button type="button" className="btn" disabled={state.status === "running"} onClick={() => void generate()}>
        {state.status === "running" ? translate("Generating master document…") : translate("Generate master Markdown")}
      </button>
      {state.status === "saved" && (
        <>
          <p className="note" role="status">{t("Saved to")} <code>{state.path}</code></p>
          {nexusStudio && <button type="button" className="btn" onClick={() => go("studio")}>{t("Open in Arthur Trinity")}</button>}
        </>
      )}
      {state.status === "failed" && <p role="alert">{state.message}</p>}
    </section>
  );
}
