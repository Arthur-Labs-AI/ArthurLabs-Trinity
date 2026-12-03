import { CaptureDialog } from "../features/capture/CaptureDialog";
import { ConnectionsScreen } from "../features/graph/ConnectionsScreen";
import { HomeScreen } from "../features/home/HomeScreen";
import { IdeasScreen } from "../features/ideas/IdeasScreen";
import { EvolutionScreen } from "../features/lineage/EvolutionScreen";
import { MobileApp } from "../features/mobile/MobileApp";
import { AskScreen } from "../features/recall/AskScreen";
import { ReviewScreen } from "../features/review/ReviewScreen";
import { useProjects } from "../features/projects/projects-context";
import { MobileSetupFlow } from "../features/setup/MobileSetupFlow";
import { SetupFlow } from "../features/setup/SetupFlow";
import { useAiConfig } from "../features/setup/ai-config-context";
import { SettingsScreen } from "../features/settings/SettingsScreen";
import { useArthurClient } from "../hooks/use-arthur-client";
import { useLayoutMode } from "./layout-mode";
import { useNavigation } from "./navigation";
import { NexusStudio } from "../features/studio/NexusStudio";
import { SentrySetup } from "../features/studio/SentrySetup";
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
      {screen === "sentry" && <SentrySetup />}
      <CaptureDialog />
    </Shell>
  );
}

/**
 * Mobile clients capture and sync without the processing setup. Desktop keeps both responsive presentations;
 * resizing its window across the breakpoint keeps the user's place and processing tools.
 */
export function App() {
  const narrow = useLayoutMode() === "mobile";
  const ai = useAiConfig();
  const client = useArthurClient();
  const projects = useProjects();
  const captureOnly = client.kind === "mobile";
  const mobile = captureOnly || narrow;
  const needsNamedProject = ai.config?.defaultGraphEmbedding != null && projects.status === "ready" && !projects.projects.some((project) => !project.isInbox);
  // Capture devices need the project inventory, but never wait for processing-provider setup.
  if (ai.status === "loading" && client.kind !== "preview") return null;
  if (ai.status === "ready" && ai.config && !ai.config.setupCompleted) return captureOnly ? <MobileSetupFlow /> : <SetupFlow />;
  if (projects.status === "loading" && client.kind !== "preview") return null;
  if (!captureOnly && needsNamedProject) return <SetupFlow />;
  return mobile ? <MobileApp /> : <DesktopApp />;
}
