import { useEffect, type CSSProperties } from "react";
import { useNavigation, type Screen } from "../../app/navigation";
import { WorkspaceSwitcher } from "../../app/WorkspaceSwitcher";
import { useArthurClient } from "../../hooks/use-arthur-client";
import { NexusStudio } from "../studio/NexusStudio";
import { SentrySetup } from "../studio/SentrySetup";
import { TRINITY_PAGES } from "../../app/trinity-pages";
import { Icon, Mark, type IconName } from "../../components/icons";
import { useAsk } from "../recall/ask-context";
import { useCaptures } from "../capture/captures-context";
import { MobileBackLayer } from "./MobileBackLayer";
import { MobileConnections } from "./MobileConnections";
import { MobileEvolution } from "./MobileEvolution";
import { MobileHome } from "./MobileHome";
import { MobileIdeaDetail } from "./MobileIdeaDetail";
import { MobileIdeas } from "./MobileIdeas";
import { RefreshButton } from "../../components/RefreshButton";
import { ProjectChip, ProjectSheet } from "./MobileProjects";
import { MobileAsk } from "../recall/MobileAsk";
import { isAskShortcut } from "../../app/shortcuts";
import { MobileSettings } from "./MobileSettings";
import { MobileReview, MobileReviewItem } from "../review/MobileReview";
import { MobileNavProvider, useMobileNav } from "./mobile-nav";
import { useViewport } from "./use-viewport";
import "./mobile.css";
import { useT, translate, msg } from "../../i18n";

type Tab = Exclude<Screen, "settings" | "review" | "studio" | "sentry">;
const LEFT: { screen: Tab; label: string; icon: IconName }[] = [
  { screen: "home", label: msg("Home"), icon: "home" },
  { screen: "ideas", label: msg("Ideas"), icon: "ideas" },
];
const RIGHT: { screen: Tab; label: string; icon: IconName }[] = [
  { screen: "connections", label: msg("Connections"), icon: "connections" },
  { screen: "evolution", label: msg("Evolution"), icon: "evolution" },
];

/** Settings lives at the top right of every tab, never in the bar. */
export function SettingsButton({ showRefresh = true }: { showRefresh?: boolean }) {
  const t = useT();
  const { openSettings } = useMobileNav();
  return (
    <>
      <ProjectChip />
      {showRefresh && <RefreshButton variant="mobile" />}
      <button type="button" className="m-iconbtn" aria-label={t("Settings")} onClick={openSettings}>
        <Icon name="settings" />
      </button>
    </>
  );
}

export function MobileBrand() {
  const t = useT();
  const { nexusStudio } = useArthurClient();
  if (nexusStudio) return <span className="m-spacer" />;
  return (
    <div className="m-brandrow">
      <Mark size={24} />
      <b>{t("Arthur Studio")}</b>
    </div>
  );
}

function pad(n: number): string {
  return String(n).padStart(2, "0");
}

/** A recording is a moment, not a state of a form: it takes the whole screen and hides the bar. */
function Recording() {
  const t = useT();
  const captureOnly = useArthurClient().kind === "mobile";
  const { voiceState, voiceMode, voiceSample, stopVoice, cancelVoice } = useCaptures();
  const { go } = useNavigation();
  const seconds = Math.floor(voiceSample.elapsedMs / 1000);
  const live = voiceState === "recording" && voiceSample.phase === "recording";
  const canFinish = live || voiceState === "ready";
  const label = voiceState === "ready" ? t("Recording limit reached") :
    voiceState === "requesting_permission" ? t("Requesting microphone permission…") :
    voiceState === "cancelling" ? t("Discarding recording…") :
      voiceState === "starting" ? t("Starting the microphone…") :
        live ? t("Listening") : t("Finalizing recording…");

  return (
    <div className="m-rec" role="dialog" aria-modal="true" aria-label={t("Recording")}>
      <div className="m-rec-top">
        <button type="button" className="m-pbtn ghost" onClick={() => void cancelVoice()} disabled={!canFinish}>
          <Icon name="x" />
          {t("Discard")}
        </button>
      </div>
      <div className="m-rec-mid">
        <div className="m-rec-thread" aria-hidden="true" />
        {live && <div className="m-rec-live" aria-hidden="true" style={{ "--mic-level": voiceSample.level } as CSSProperties} />}
        <p className="m-rec-label" role="status">
          {label}
        </p>
        <div className="m-rec-clock" role="timer" aria-label={translate("{p0} minutes {p1} seconds", { p0: Math.floor(seconds / 60), p1: seconds % 60 })}>
          {Math.floor(seconds / 60)}:{pad(seconds % 60)}
        </div>
        <p className="m-rec-cue">{captureOnly ? t("Capture now. Organize on your computer after syncing.") : t("Say it however it comes. Arthur organizes it after.")}</p>
      </div>
      <div className="m-rec-bottom">
        <button
          type="button"
          className="m-rec-stop"
          disabled={!canFinish}
          onClick={() => {
            go("home");
            void stopVoice();
          }}
        >
          <i aria-hidden="true" />
          {t("Stop and save")}
        </button>
        <p className="m-rec-fine">{voiceMode === "cloud"
          ? t("Audio is sent for transcription. If retry is available, Arthur can keep the audio on this device for up to 15 minutes.")
          : t("Audio stays on this device for transcription and is deleted afterwards.")}</p>
      </div>
    </div>
  );
}

function Tab({ item }: { item: { screen: Tab; label: string; icon: IconName } }) {
  const { screen, go } = useNavigation();
  const { closeAllPages, pages } = useMobileNav();
  const current = screen === item.screen && pages.length === 0;
  return (
    <button
      type="button"
      className="m-tab"
      aria-current={current ? "page" : undefined}
      onClick={() => {
        closeAllPages();
        go(item.screen);
      }}
    >
      <Icon name={item.icon} />
      <span>{translate(item.label)}</span>
    </button>
  );
}

function TabBar() {
  const t = useT();
  const { capture } = useMobileNav();
  return (
    <nav className="m-tabbar" aria-label={t("Primary")}>
      {LEFT.map((item) => (
        <Tab key={item.screen} item={item} />
      ))}
      <button type="button" className="m-tab m-tab-cap" aria-label={t("Capture")} onClick={capture}>
        <Icon name="mic" />
        <span>{t("Capture")}</span>
      </button>
      {RIGHT.map((item) => (
        <Tab key={item.screen} item={item} />
      ))}
    </nav>
  );
}

function Frame() {
  const t = useT();
  const { mode, screen, go } = useNavigation();
  const client = useArthurClient();
  const { nexusStudio, sentrySetup } = client;
  const captureOnly = client.kind === "mobile";
  const trinity = mode === "trinity" && Boolean(nexusStudio);
  const { pages, typing, projectSheet, openAsk } = useMobileNav();
  const { requestFocus } = useAsk();
  const { voiceState, voiceFailure, discardVoice } = useCaptures();
  const { height, keyboardOpen } = useViewport();
  const top = pages.at(-1);
  const tab: Tab = screen === "settings" || screen === "review" || screen === "studio" || screen === "sentry" ? "home" : screen;
  const recording = voiceState === "recording" || voiceState === "ready" || voiceState === "starting" || voiceState === "requesting_permission" ||
    voiceState === "finalizing" || (voiceState === "cancelling" && voiceFailure?.code !== "stt_retryable");
  // The retry card lives on Home. Leaving Home (another tab, a page, Settings) leaves the retry flow, and the
  // recording kept for it is deleted: it is never held for a user who has gone elsewhere.
  const retryOpenHere = !trinity && voiceFailure?.code === "stt_retryable" && tab === "home" && top === undefined;
  useEffect(() => {
    if (voiceFailure?.code === "stt_retryable" && !retryOpenHere && voiceState === "retryable") void discardVoice();
  }, [voiceFailure, retryOpenHere, voiceState, discardVoice]);
  // A narrow desktop window gets this shell too, and its keyboard still reaches Ask Arthur.
  useEffect(() => {
    if (trinity || captureOnly) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (!isAskShortcut(event)) return;
      event.preventDefault();
      openAsk();
      requestFocus();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [trinity, captureOnly, openAsk, requestFocus]);
  const hideBar = trinity || keyboardOpen || top !== undefined || (typing && tab === "home");

  return (
    <div className="m-app" style={height !== null ? { height } : undefined}>
      {pages.map((_, index) => (
        <MobileBackLayer key={index} />
      ))}
      {nexusStudio && !top && <header className="m-workspace-bar">
        <WorkspaceSwitcher />
        {trinity && <SettingsButton showRefresh={false} />}
      </header>}
      <div className="m-screen" aria-hidden={top ? true : undefined} inert={top ? true : undefined}>
        {trinity ? <div className="m-scroll">
          {sentrySetup && <nav className="m-trinity-pages" aria-label={translate("Arthur Trinity")}>
            {TRINITY_PAGES.map((page) => (
              <button key={page.screen} type="button" className="btn" aria-current={screen === page.screen ? "page" : undefined} onClick={() => go(page.screen)}>{translate(page.label)}</button>
            ))}
          </nav>}
          {screen === "sentry" ? <SentrySetup /> : <NexusStudio />}
        </div> : <>
          {tab === "home" && <MobileHome />}
          {tab === "ideas" && <MobileIdeas />}
          {tab === "connections" && <MobileConnections />}
          {tab === "evolution" && <MobileEvolution />}
        </>}
        {voiceState === "transcribing" && (trinity || tab !== "home") && (
          <p className="m-strip" role="status">
            {t("Transcribing…")}
          </p>
        )}
      </div>
      {top?.kind === "idea" && <MobileIdeaDetail key={`${pages.length}-${top.id}`} objectId={top.id} />}
      {top?.kind === "settings" && <MobileSettings />}
      {top?.kind === "ask" && <MobileAsk />}
      {top?.kind === "review" && <MobileReview />}
      {top?.kind === "review-item" && <MobileReviewItem key={`${pages.length}-${top.id}`} id={top.id} />}
      {!hideBar && <TabBar />}
      {projectSheet && <ProjectSheet />}
      {recording && <Recording />}
    </div>
  );
}

/** Marginalia Mobile: a bottom tab bar, one column, full-screen pages and bottom sheets. */
export function MobileApp() {
  return (
    <MobileNavProvider>
      <Frame />
    </MobileNavProvider>
  );
}
