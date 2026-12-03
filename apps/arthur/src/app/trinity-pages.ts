import type { IconName } from "../components/icons";
import { msg } from "../i18n";

/** Arthur Trinity's pages, shared by the sidebar and the narrow layout. */
export const TRINITY_PAGES: { screen: "studio" | "sentry"; label: string; icon: IconName }[] = [
  { screen: "studio", label: msg("Project run"), icon: "connections" },
  { screen: "sentry", label: msg("Sentry models"), icon: "check" },
];
