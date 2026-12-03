import { useAiConfig } from "../setup/ai-config-context";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { Capture, MicrophonePermissionState, VoiceCaptureErrorCode, VoiceCapturePhase, VoiceCaptureStatus, SpeechRecognitionMode } from "@arthur/contracts";
import { VoiceCaptureError } from "../../client/arthur-client";
import { useArthurClient } from "../../hooks/use-arthur-client";
import { useProjects } from "../projects/projects-context";
import { getLanguage, translate } from "../../i18n";

export type VoiceState = VoiceCapturePhase;

export function isVoiceBusy(phase: VoiceState): boolean {
  return phase === "requesting_permission" || phase === "starting" || phase === "recording" ||
    phase === "ready" || phase === "finalizing" || phase === "transcribing" || phase === "cancelling";
}

/** Why the last voice attempt failed. `message` is safe to show; `code` lets a screen explain what happens next. */
export interface VoiceFailure {
  code: VoiceCaptureErrorCode;
  message: string;
}

export interface CapturesState {
  status: "loading" | "ready" | "error";
  captures: Capture[];
  saving: boolean;
  /** Last load, save or voice failure. Cleared by the next successful operation. */
  error: string | null;
  /** The last voice failure, until the next voice attempt, save or `dismissVoiceFailure`. Mirrors `error` for voice only. */
  voiceFailure: VoiceFailure | null;
  dismissVoiceFailure: () => void;
  /**
   * The microphone permission as the platform reports it, read without asking (see `ArthurClient.getMicrophonePermission`).
   * Refreshed on launch, when the app comes back to the foreground (for example from the system settings), and after
   * every start attempt. `unknown` until the first answer, and on platforms without voice.
   */
  micPermission: MicrophonePermissionState;
  /** True when recording can start immediately, with no dialog. */
  micKnownGranted: boolean;
  /** Opens this app's page in the system settings, where a permanently refused microphone can be allowed. */
  openAppSettings: () => Promise<void>;
  /**
   * Transcribes again the recording that was kept after a retryable failure (`voiceFailure.code === "stt_retryable"`),
   * without recording again.
   */
  retryVoice: () => Promise<boolean>;
  /** Deletes the recording kept for a retry, and clears the failure that offered it. */
  discardVoice: () => Promise<void>;
  /** Discards an in-progress recording without transcribing it. */
  cancelVoice: () => Promise<void>;
  /**
   * A capture by id: from the active project's list, or from the ones fetched by `ensure`. Provenance needs this because
   * an idea can live in a different project than the Capture it came from.
   */
  captureOf: (captureId: string) => Capture | undefined;
  /** Fetches (in ONE request) the captures among `captureIds` that are not in the active project's list, once each. */
  ensure: (captureIds: readonly string[]) => void;
  /** Resolves true when the capture was durably saved. */
  save: (content: string) => Promise<boolean>;
  voiceState: VoiceState;
  voiceMode: SpeechRecognitionMode;
  voiceSample: VoiceCaptureStatus;
  startVoice: () => Promise<void>;
  /** Stops recording and waits for the transcript to be saved as a capture. */
  stopVoice: () => Promise<boolean>;
  /**
   * Runs `listener` once for every capture that was durably saved (typed or voice), AFTER it is persisted and shown.
   * A listener can never fail or delay a capture: its errors are swallowed here. Returns the unsubscribe function.
   */
  subscribe: (listener: (capture: Capture) => void) => () => void;
}

const messageOf = (error: unknown): string => (error instanceof Error ? error.message : String(error));
const failureOf = (error: unknown): VoiceFailure => ({ code: error instanceof VoiceCaptureError ? error.code : "capture_failed", message: messageOf(error) });

export function useCapturesState(): CapturesState {
  const client = useArthurClient();
  const { recognition } = useAiConfig();
  const [voiceMode, setVoiceMode] = useState<SpeechRecognitionMode>("cloud");
  const { activeProjectId, dataVersion } = useProjects();
  // The project a capture is made in is the one active when it is made, read at that moment (not at render time).
  const activeRef = useRef<string | null>(activeProjectId);
  activeRef.current = activeProjectId;
  const shownScope = useRef<string | null>(null);
  /** The active project now. Normally already known; a capture made before the first read finishes asks the store itself. */
  const currentProjectId = useCallback(async (): Promise<string> => activeRef.current ?? (await client.getActiveProject()).id, [client]);
  const [status, setStatus] = useState<CapturesState["status"]>("loading");
  const [captures, setCaptures] = useState<Capture[]>([]);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [voiceState, setVoiceState] = useState<VoiceState>("idle");
  const [voiceSample, setVoiceSample] = useState<VoiceCaptureStatus>({ phase: "idle", elapsedMs: 0, level: 0 });
  const [voiceFailure, setVoiceFailure] = useState<VoiceFailure | null>(null);
  // Mirrors "a recording is kept for a retry", so leaving the retry flow by any route can delete it.
  const keptRef = useRef(false);
  const [micPermission, setMicPermission] = useState<MicrophonePermissionState>("unknown");
  // Mirrors `voiceState` so event handlers and cleanup see the current value.
  const voiceRef = useRef<VoiceState>("idle");
  const voiceGeneration = useRef(0);
  const changeVoiceState = useCallback((next: VoiceState) => {
    voiceRef.current = next;
    setVoiceState(next);
    setVoiceSample((previous) => ({
      phase: next,
      elapsedMs: next === "finalizing" || next === "cancelling" ? previous.elapsedMs : 0,
      level: 0,
    }));
  }, []);

  useEffect(() => {
    // Captures are scoped to the active project; wait until it is known.
    if (activeProjectId === null) return;
    let cancelled = false;
    if (shownScope.current !== activeProjectId) {
      shownScope.current = activeProjectId;
      setCaptures([]); // never show the previous project's captures while this one loads
    }
    setStatus("loading");
    client.listCaptures({ projectId: activeProjectId }).then(
      (loaded) => {
        if (cancelled) return;
        setCaptures(loaded);
        setError(null);
        setStatus("ready");
      },
      (failure: unknown) => {
        if (cancelled) return;
        setError(messageOf(failure));
        setStatus("error");
      },
    );
    return () => {
      cancelled = true;
    };
  }, [client, activeProjectId, dataVersion]);

  // The permission is only ever READ here: reading must never prompt. It is re-read when the app returns to the
  // foreground, which is how a user who just allowed the microphone in the system settings is noticed.
  const refreshMicPermission = useCallback(async () => {
    if (!client.capabilities.voiceCapture) return;
    try {
      setMicPermission(await client.getMicrophonePermission());
    } catch {
      /* an unreadable permission is the same as an unknown one */
    }
  }, [client]);
  useEffect(() => {
    void refreshMicPermission();
    const onVisible = () => {
      if (document.visibilityState === "visible") void refreshMicPermission();
    };
    document.addEventListener("visibilitychange", onVisible);
    return () => document.removeEventListener("visibilitychange", onVisible);
  }, [refreshMicPermission]);

  useEffect(() => {
    keptRef.current = voiceFailure?.code === "stt_retryable";
  }, [voiceFailure]);

  // A refusal that has since been undone (the user allowed the microphone in the system settings) is no longer true.
  useEffect(() => {
    if (micPermission === "granted") setVoiceFailure((current) => (current?.code === "microphone_permission_denied" ? null : current));
  }, [micPermission]);

  const [others, setOthers] = useState<ReadonlyMap<string, Capture>>(new Map());
  const asked = useRef(new Set<string>());
  const byId = useMemo(() => new Map(captures.map((capture) => [capture.id, capture])), [captures]);
  const captureOf = useCallback((captureId: string) => byId.get(captureId) ?? others.get(captureId), [byId, others]);
  const ensure = useCallback(
    (captureIds: readonly string[]) => {
      // Until the active project's own list has loaded, "missing" would just mean "not loaded yet".
      if (status !== "ready") return;
      const missing = [...new Set(captureIds)].filter((id) => !byId.has(id) && !asked.current.has(id));
      if (missing.length === 0) return;
      for (const id of missing) asked.current.add(id);
      client.getCaptures(missing).then(
        (found) => setOthers((current) => new Map([...current, ...found.map((capture): [string, Capture] => [capture.id, capture])])),
        () => missing.forEach((id) => asked.current.delete(id)),
      );
    },
    [client, byId, status],
  );

  const listeners = useRef(new Set<(capture: Capture) => void>());
  const subscribe = useCallback((listener: (capture: Capture) => void) => {
    listeners.current.add(listener);
    return () => {
      listeners.current.delete(listener);
    };
  }, []);

  const addCapture = useCallback((created: Capture) => {
    // A capture finished after the user switched project belongs to the project it was made in: it is not shown in this one.
    if (created.projectId === activeRef.current) setCaptures((current) => [created, ...current]);
    setError(null);
    setVoiceFailure(null);
    setStatus("ready");
    // The capture is persisted and visible. Whatever follows (auto-organizing) must never be able to undo or fail it.
    for (const listener of [...listeners.current]) {
      try {
        listener(created);
      } catch {
        /* a subscriber's problem is not the capture's */
      }
    }
  }, []);

  const save = useCallback(
    async (content: string): Promise<boolean> => {
      setSaving(true);
      try {
        const wasKept = keptRef.current;
        addCapture(await client.createCapture({ source: "text", content, projectId: await currentProjectId() }));
        if (wasKept) {
          void client.discardVoiceRecording().catch(() => undefined);
          if (voiceRef.current === "retryable") changeVoiceState("cancelled");
        }
        return true;
      } catch (failure) {
        setError(messageOf(failure));
        return false;
      } finally {
        setSaving(false);
      }
    },
    [client, addCapture, currentProjectId, changeVoiceState],
  );

  const reportVoiceFailure = useCallback((failure: unknown) => {
    const reason = failureOf(failure);
    setError(reason.message);
    setVoiceFailure(reason);
    changeVoiceState(reason.code === "stt_retryable" ? "retryable" :
      reason.code === "recording_interrupted" ? "interrupted" : "failed");
    if (reason.code === "microphone_permission_denied") void refreshMicPermission();
  }, [changeVoiceState, refreshMicPermission]);

  const startVoice = useCallback(async () => {
    if (isVoiceBusy(voiceRef.current) || (client.kind !== "preview" && !recognition)) return;
    const mode = recognition?.mode ?? "cloud";
    setVoiceMode(mode);
    voiceGeneration.current++;
    changeVoiceState(micPermission === "granted" ? "starting" : "requesting_permission");
    setError(null);
    setVoiceFailure(null);
    try {
      const project = await currentProjectId();
      if (client.kind === "preview") await client.startVoiceCapture(project, getLanguage());
      else await client.startVoiceCapture(project, getLanguage(), mode);
      setMicPermission("granted");
      changeVoiceState("recording");
    } catch (failure) {
      reportVoiceFailure(failure);
    }
  }, [client, changeVoiceState, currentProjectId, micPermission, recognition, reportVoiceFailure]);

  const stopVoice = useCallback(async () => {
    if (voiceRef.current !== "recording" && voiceRef.current !== "ready") return false;
    changeVoiceState(client.kind === "preview" ? "transcribing" : "finalizing");
    try {
      addCapture(await client.finishVoiceCapture());
      changeVoiceState("saved");
      return true;
    } catch (failure) {
      reportVoiceFailure(failure);
      return false;
    }
  }, [client, addCapture, changeVoiceState, reportVoiceFailure]);

  const retryVoice = useCallback(async () => {
    if (voiceRef.current !== "retryable") return false;
    changeVoiceState("transcribing");
    setError(null);
    setVoiceFailure(null);
    try {
      addCapture(await client.retryVoiceTranscription());
      changeVoiceState("saved");
      return true;
    } catch (failure) {
      reportVoiceFailure(failure);
      return false;
    }
  }, [client, addCapture, changeVoiceState, reportVoiceFailure]);

  const discardVoice = useCallback(async () => {
    if (voiceRef.current !== "retryable") return;
    changeVoiceState("cancelling");
    try {
      await client.discardVoiceRecording();
      setVoiceFailure(null);
      setError(null);
      changeVoiceState("cancelled");
    } catch (failure) {
      setError(messageOf(failure));
      changeVoiceState("retryable");
    }
  }, [client, changeVoiceState]);

  const openAppSettings = useCallback(async () => {
    try {
      await client.openAppSettings();
    } catch (failure) {
      setError(messageOf(failure));
    }
  }, [client]);

  const cancelVoice = useCallback(async (interrupted = false) => {
    const previous = voiceRef.current;
    if (previous !== "recording" && previous !== "ready") return;
    changeVoiceState("cancelling");
    try {
      await client.cancelVoiceCapture();
      if (interrupted) {
        reportVoiceFailure(new VoiceCaptureError("recording_interrupted", translate("Recording stopped because Arthur left the foreground. Nothing was saved.")));
      } else {
        changeVoiceState("cancelled");
      }
    } catch (failure) {
      setError(messageOf(failure));
      changeVoiceState(previous); // The native service still owns the recording.
    }
  }, [client, changeVoiceState, reportVoiceFailure]);

  const dismissVoiceFailure = useCallback(() => {
    if (keptRef.current) {
      void discardVoice();
    } else {
      setVoiceFailure(null);
    }
  }, [discardVoice]);

  // The platform owns time, amplitude, and spontaneous transitions. Keep at most one IPC read in flight.
  const observeVoice = voiceState === "recording" || voiceState === "ready" || voiceState === "finalizing";
  useEffect(() => {
    if (!observeVoice) return;
    let active = true;
    let next: ReturnType<typeof setTimeout>;
    const poll = async () => {
      try {
        const generation = voiceGeneration.current;
        const native = await client.getVoiceStatus();
        if (!active || generation !== voiceGeneration.current) return;
        if (voiceRef.current === "recording" || voiceRef.current === "ready") {
          if (native.phase === "ready" && document.visibilityState === "hidden") {
            void cancelVoice(true);
          } else if (native.phase === "ready" && voiceRef.current !== "ready") {
            changeVoiceState("ready");
          } else if (native.phase === "interrupted" || native.phase === "failed") {
            // Finish consumes the native error and clears the backend session without transcribing.
            void stopVoice();
            return;
          }
          setVoiceSample(native);
        } else if (voiceRef.current === "finalizing" && native.phase === "transcribing") {
          changeVoiceState("transcribing");
        }
      } catch {
        // A telemetry failure must not prevent Stop or Discard from reaching the recorder.
      } finally {
        if (active) next = setTimeout(() => void poll(), 100);
      }
    };
    void poll();
    return () => {
      active = false;
      clearTimeout(next);
    };
  }, [client, observeVoice, stopVoice, cancelVoice, changeVoiceState]);

  // Native lifecycle handlers cover suspension even when the webview cannot run.
  useEffect(() => {
    const onVisibilityChange = () => {
      if (document.visibilityState === "hidden") void cancelVoice(true);
    };
    document.addEventListener("visibilitychange", onVisibilityChange);
    return () => {
      document.removeEventListener("visibilitychange", onVisibilityChange);
      if (voiceRef.current === "recording" || voiceRef.current === "ready") void client.cancelVoiceCapture().catch(() => undefined);
    };
  }, [client, cancelVoice]);

  return { status, captures, captureOf, ensure, saving, error, save, voiceState, voiceMode, voiceSample, startVoice, stopVoice, voiceFailure, dismissVoiceFailure, micPermission, micKnownGranted: micPermission === "granted", openAppSettings, retryVoice, discardVoice, cancelVoice, subscribe };
}
