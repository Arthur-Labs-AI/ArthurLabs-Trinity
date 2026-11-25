import { useEffect, type ReactNode } from "react";
import { useCaptures } from "../features/capture/captures-context";
import { useKnowledge } from "../features/knowledge/knowledge-context";
import { RefreshButton } from "../components/RefreshButton";
import { useArthurClient } from "../hooks/use-arthur-client";
import { ProjectSwitcher } from "../features/projects/ProjectSwitcher";
import { Icon, Mark, type IconName } from "../components/icons";
import { useNavigation, type Screen } from "./navigation";
import { useAsk } from "../features/recall/ask-context";
import { useReview } from "../features/review/review-context";
import { isAskShortcut, isMod, modLabel } from "./shortcuts";
import { useT, translate, msg } from "../i18n";

const ITEMS: { screen: Exclude<Screen, "settings">; label: string; icon: IconName }[] = [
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
  const { screen, go, openCapture, captureOpen } = useNavigation();
  const { nexusStudio } = useArthurClient();
  const { objects, jobs, distilling } = useKnowledge();
  const { voiceState, stopVoice } = useCaptures();
  const { requestFocus } = useAsk();
  const review = useReview();

  useEffect(() => {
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
  }, [openCapture, captureOpen, go, requestFocus]);

  // Organizing happens in the background, so its outcome must be visible from every screen, not only Home.
  const failed = [...jobs.values()].filter((job) => job.status === "failed").length;

  // A recording must never run invisibly: show it whenever the composer itself is not on screen.
  const composerVisible = screen === "home" || captureOpen;
  const showRecording = !composerVisible && (voiceState === "recording" || voiceState === "starting" || voiceState === "transcribing");

  return (
    <div className="app">
      <aside className="rail" aria-label={t("Sidebar")}>
        <div className="brand">
          <Mark />
          <b>{t("Arthur Studio")}</b>
        </div>
        <ProjectSwitcher />
        <button type="button" className="capture-btn" onClick={openCapture}>
          <Icon name="plus" />
          {t("Capture")}
          <kbd>{modLabel()} {t("N")}</kbd>
        </button>
        {showRecording && (
          <div className="rec-pill">
            <i className="dot" aria-hidden="true" />
            <span>{voiceState === "transcribing" ? translate("Transcribing") : translate("Recording")}</span>
            {voiceState === "recording" && (
              <button type="button" className="btn" onClick={() => void stopVoice()} aria-label={t("Stop recording from the sidebar")}>
                {t("Stop")}
              </button>
            )}
          </div>
        )}
        <nav className="nav" aria-label={t("Primary")}>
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
          {nexusStudio && (
            <button type="button" aria-current={screen === "studio" ? "page" : undefined} onClick={() => go("studio")}>
              <Icon name="connections" />
              {t("Arthur Studio")}
            </button>
          )}
        </nav>
        <div className="rail-spacer" />
        <nav className="nav" aria-label={t("Secondary")}>
          <RefreshButton variant="rail" />
          <button type="button" aria-current={screen === "settings" ? "page" : undefined} onClick={() => go("settings")}>
            <Icon name="settings" />
            {t("Settings")}
          </button>
        </nav>
        <div className="rail-foot">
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
        </div>
      </aside>
      <main className="main" id="main">
        {children}
      </main>
    </div>
  );
}
