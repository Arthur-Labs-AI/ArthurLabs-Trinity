import { createContext, useCallback, useContext, useMemo, useState, type ReactNode } from "react";

export type Screen = "home" | "ideas" | "connections" | "evolution" | "review" | "ask" | "settings" | "studio";

export type WorkspaceMode = "knowledge" | "trinity";
type StudioScreen = Exclude<Screen, "studio" | "settings">;

interface Location {
  mode: WorkspaceMode;
  studioScreen: StudioScreen;
  settingsOpen: boolean;
}

export interface Navigation {
  mode: WorkspaceMode;
  switchMode: (mode: WorkspaceMode) => void;
  screen: Screen;
  /** The idea the user is looking at. Shared, so "Open in Connections" lands on the same idea. */
  focusId: string | null;
  /** Switches screen. Pass `focusId` to also change which idea is in focus; omit it to keep the current one. */
  go: (screen: Screen, focusId?: string | null) => void;
  focus: (focusId: string | null) => void;
  captureOpen: boolean;
  openCapture: () => void;
  closeCapture: () => void;
}

const NavigationContext = createContext<Navigation | null>(null);

export function NavigationProvider({ initialScreen = "home", children }: { initialScreen?: Screen; children: ReactNode }) {
  const [location, setLocation] = useState<Location>({
    mode: initialScreen === "studio" ? "trinity" : "knowledge",
    studioScreen: initialScreen === "studio" || initialScreen === "settings" ? "home" : initialScreen,
    settingsOpen: initialScreen === "settings",
  });
  const { mode, studioScreen, settingsOpen } = location;
  const screen: Screen = settingsOpen ? "settings" : mode === "trinity" ? "studio" : studioScreen;
  const [focusId, setFocusId] = useState<string | null>(null);
  const [captureOpen, setCaptureOpen] = useState(false);

  const go = useCallback((next: Screen, id?: string | null) => {
    setLocation((current) => {
      if (next === "settings") return { ...current, settingsOpen: true };
      if (next === "studio") return { ...current, mode: "trinity", settingsOpen: false };
      return { mode: "knowledge", studioScreen: next, settingsOpen: false };
    });
    if (id !== undefined) setFocusId(id);
  }, []);
  const switchMode = useCallback((next: WorkspaceMode) => {
    setLocation((current) => ({ ...current, mode: next, settingsOpen: false }));
  }, []);
  const openCapture = useCallback(() => setCaptureOpen(true), []);
  const closeCapture = useCallback(() => setCaptureOpen(false), []);

  const value = useMemo<Navigation>(() => ({ mode, switchMode, screen, focusId, go, focus: setFocusId, captureOpen, openCapture, closeCapture }),
    [mode, switchMode, screen, focusId, go, captureOpen, openCapture, closeCapture]);
  return <NavigationContext.Provider value={value}>{children}</NavigationContext.Provider>;
}

export function useNavigation(): Navigation {
  const value = useContext(NavigationContext);
  if (!value) throw new Error("useNavigation must be used inside <NavigationProvider>");
  return value;
}
