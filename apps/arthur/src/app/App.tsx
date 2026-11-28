import { CaptureDialog } from "../features/capture/CaptureDialog";
import { ConnectionsScreen } from "../features/graph/ConnectionsScreen";
import { HomeScreen } from "../features/home/HomeScreen";
import { IdeasScreen } from "../features/ideas/IdeasScreen";
import { EvolutionScreen } from "../features/lineage/EvolutionScreen";
import { MobileApp } from "../features/mobile/MobileApp";
import { AskScreen } from "../features/recall/AskScreen";
import { ReviewScreen } from "../features/review/ReviewScreen";
import { useProjects } from "../features/projects/projects-context";
import { SetupFlow } from "../features/setup/SetupFlow";
import { useAiConfig } from "../features/setup/ai-config-context";
import { SettingsScreen } from "../features/settings/SettingsScreen";
import { useArthurClient } from "../hooks/use-arthur-client";
import { useLayoutMode } from "./layout-mode";
import { useNavigation } from "./navigation";
import { NexusStudio } from "../features/studio/NexusStudio";
import { Shell } from "./Shell";

/** Marginalia Desktop: the rail and the three-region screens. Unchanged by the mobile shell. */
function DesktopApp() {
  const { screen } = useNavigation();
  return (
    <Shell>
      {screen === "home" && <HomeScreen />}
      {screen === "ideas" && <IdeasScreen />}
      {screen === "connections" && <ConnectionsScreen />}
      {screen === "evolution" && <EvolutionScreen />}
      {screen === "review" && <ReviewScreen />}
      {screen === "ask" && <AskScreen />}
      {screen === "settings" && <SettingsScreen />}
      {screen === "studio" && <NexusStudio />}
      <CaptureDialog />
    </Shell>
  );
}

/**
 * One application, two presentations. Both read the same client, hooks, contracts and navigation state, so resizing
 * a window across the breakpoint keeps the user's place; only the presentation changes.
 */
export function App() {
  const mobile = useLayoutMode() === "mobile";
  const ai = useAiConfig();
  const client = useArthurClient();
  const projects = useProjects();
  const needsNamedProject = ai.config?.defaultGraphEmbedding !== undefined && projects.status === "ready" && !projects.projects.some((project) => !project.isInbox);
  // Wait for the native setup and project inventory before showing the workspace.
  if (ai.status === "loading" && client.kind !== "preview") return null;
  if (ai.status === "ready" && ai.config && !ai.config.setupCompleted) return <SetupFlow />;
  if (projects.status === "loading" && client.kind !== "preview") return null;
  if (needsNamedProject) return <SetupFlow />;
  return mobile ? <MobileApp /> : <DesktopApp />;
}
