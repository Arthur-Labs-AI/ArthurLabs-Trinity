import { useEffect, type ReactNode } from "react";
import { useCaptures } from "../features/capture/captures-context";
import { useKnowledge } from "../features/knowledge/knowledge-context";
import { RefreshButton } from "../components/RefreshButton";
import { useArthurClient } from "../hooks/use-arthur-client";
import { ProjectSwitcher } from "../features/projects/ProjectSwitcher";
import { Icon, type IconName } from "../components/icons";
import { useNavigation, type Screen } from "./navigation";
import { useAsk } from "../features/recall/ask-context";
import { useReview } from "../features/review/review-context";
import { isAskShortcut, isMod, modLabel } from "./shortcuts";
import { useT, translate, msg } from "../i18n";
import { WorkspaceSwitcher } from "./WorkspaceSwitcher";
import { TRINITY_PAGES } from "./trinity-pages";

const ITEMS: { screen: Exclude<Screen, "settings" | "sentry">; label: string; icon: IconName }[] = [
  { screen: "home", label: msg("Home"), icon: "home" },
  { screen: "ideas", label: msg("Ideas"), icon: "ideas" },
  { screen: "connections", label: msg("Connections"), icon: "connections" },
  { screen: "evolution", label: msg("Evolution"), icon: "evolution" },
  { screen: "review", label: msg("Review"), icon: "check" },
  { screen: "ask", label: msg("Ask Arthur"), icon: "ask" },
];

/**
 * The rail and the global Capture action. Capture is a verb you perform from anywhere, so it is a button here
 * and a shortcut, not a page.
 */
export function Shell({ children }: { children: ReactNode }) {
  const t = useT();
  const { mode, screen, go, openCapture, captureOpen } = useNavigation();
  const { nexusStudio, sentrySetup } = useArthurClient();
  const trinity = mode === "trinity" && Boolean(nexusStudio);
  const { objects, jobs, distilling } = useKnowledge();
  const { voiceState, stopVoice } = useCaptures();
  const { requestFocus } = useAsk();
  const review = useReview();

  useEffect(() => {
    if (trinity) return;
    function onKeyDown(event: KeyboardEvent) {
      if (isMod(event) && !event.shiftKey && !event.altKey && event.key.toLowerCase() === "n") {
        event.preventDefault();
        openCapture();
      }
      // Mod+K opens Ask Arthur and puts the cursor in the question. It never takes over a modal Capture dialog.
      if (isAskShortcut(event) && !captureOpen) {
        event.preventDefault();
        go("ask");
        requestFocus();
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [trinity, openCapture, captureOpen, go, requestFocus]);

  // Organizing happens in the background, so its outcome must be visible from every screen, not only Home.
  const failed = [...jobs.values()].filter((job) => job.status === "failed").length;

  // A recording must never run invisibly: show it whenever the composer itself is not on screen.
  const composerVisible = screen === "home" || captureOpen;
  const recordingLabel = voiceState === "requesting_permission" ? t("Requesting microphone permission…")
    : voiceState === "ready" ? t("Recording limit reached")
    : voiceState === "finalizing" ? t("Finalizing recording…")
    : voiceState === "transcribing" ? translate("Transcribing")
    : voiceState === "starting" || voiceState === "recording" ? translate("Recording")
    : null;
  const showRecording = !composerVisible && recordingLabel !== null;

  return (
    <div className={trinity ? "app app--trinity" : "app"}>
      <aside className="rail" aria-label={t("Sidebar")}>
        <WorkspaceSwitcher />
        <ProjectSwitcher />
        {!trinity && <button type="button" className="capture-btn" onClick={openCapture}>
          <Icon name="plus" />
          {t("Capture")}
          <kbd>{modLabel()} {t("N")}</kbd>
        </button>}
        {showRecording && (
          <div className="rec-pill">
            <i className="dot" aria-hidden="true" />
            <span>{recordingLabel}</span>
            {(voiceState === "recording" || voiceState === "ready") && (
              <button type="button" className="btn" onClick={() => void stopVoice()} aria-label={t("Stop recording from the sidebar")}>
                {t("Stop")}
              </button>
            )}
          </div>
        )}
        {!trinity && <nav className="nav" aria-label={t("Primary")}>
          {ITEMS.map((item) => (
            <button key={item.screen} type="button" aria-current={screen === item.screen ? "page" : undefined} onClick={() => go(item.screen)}>
              <Icon name={item.icon} />
              {translate(item.label)}
              {item.screen === "ideas" && objects.length > 0 && <span className="count">{objects.length}</span>}
              {item.screen === "review" && review.count > 0 && (
                <span className="count" aria-label={translate("{count} waiting", { count: review.count })}>
                  {review.count}
                </span>
              )}
              {item.screen === "ask" && <kbd className="nav-kbd">{modLabel()} {t("K")}</kbd>}
            </button>
          ))}
        </nav>}
        {trinity && <nav className="nav" aria-label={t("Arthur Trinity")}>
          {TRINITY_PAGES.filter((page) => page.screen !== "sentry" || sentrySetup).map((page) => (
            <button key={page.screen} type="button" aria-current={screen === page.screen ? "page" : undefined} onClick={() => go(page.screen)}>
              <Icon name={page.icon} />
              {translate(page.label)}
            </button>
          ))}
        </nav>}
        <div className="rail-spacer" />
        <nav className="nav" aria-label={t("Secondary")}>
          <RefreshButton variant="rail" />
          <button type="button" aria-current={screen === "settings" ? "page" : undefined} onClick={() => go("settings")}>
            <Icon name="settings" />
            {t("Settings")}
          </button>
        </nav>
        {!trinity && <div className="rail-foot">
          {failed > 0 ? (
            <button type="button" className="foot-alert" onClick={() => go("home")}>
              <i className="dot err" aria-hidden="true" />
              {failed === 1 ? translate("1 capture couldn't be organized") : translate("{failed} captures couldn't be organized", { failed: failed })}
            </button>
          ) : distilling !== null ? (
            <b role="status">
              <i className="dot pulse" aria-hidden="true" />
              {t("Organizing…")}
            </b>
          ) : (
            <b>
              <i className="dot" aria-hidden="true" />
              {t("Ready")}
            </b>
          )}
          <span>{t("Knowledge stored locally")}</span>
        </div>}
      </aside>
      <main className="main" id="main">
        {children}
      </main>
    </div>
  );
}
