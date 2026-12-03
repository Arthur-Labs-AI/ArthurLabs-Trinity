import { describe, expect, it, vi } from "vitest";
import type { SyncStatus } from "@arthur/contracts";
import { createArthurClient, selectClientKind } from "./index";
import { DistillationError, PairingError, SyncError, VoiceCaptureError } from "./arthur-client";
import { createPreviewClient } from "./preview-client";
import type { Invoke } from "./tauri-ipc";

const validPayload = { appVersion: "0.1.0", platform: "linux" };

describe("selectClientKind", () => {
  it("uses the preview client outside Tauri", () => {
    expect(selectClientKind({ isTauri: false })).toBe("preview");
    expect(selectClientKind({ isTauri: false, tauriPlatform: "android" })).toBe("preview");
  });

  it("uses the desktop client for Tauri on desktop platforms", () => {
    for (const tauriPlatform of ["linux", "windows", "macos", undefined]) {
      expect(selectClientKind({ isTauri: true, tauriPlatform })).toBe("desktop");
    }
  });

  it("uses the mobile client for Tauri on Android and iOS", () => {
    expect(selectClientKind({ isTauri: true, tauriPlatform: "android" })).toBe("mobile");
    expect(selectClientKind({ isTauri: true, tauriPlatform: "ios" })).toBe("mobile");
  });
});

describe("createArthurClient", () => {
  it("returns a preview client that needs no native layer", async () => {
    const client = createArthurClient({ isTauri: false });
    expect(client.kind).toBe("preview");
    await expect(client.getRuntimeInfo()).resolves.toEqual({ appVersion: "0.0.0-preview", platform: "unknown" });
  });

  it.each([
    ["desktop", { isTauri: true, tauriPlatform: "linux" }],
    ["mobile", { isTauri: true, tauriPlatform: "android" }],
  ] as const)("reads runtime info over IPC for the %s client", async (kind, env) => {
    const call = vi.fn<Invoke>().mockResolvedValue(validPayload);
    const client = createArthurClient(env, call);
    expect(client.kind).toBe(kind);
    await expect(client.getRuntimeInfo()).resolves.toEqual(validPayload);
    expect(call).toHaveBeenCalledExactlyOnceWith("get_runtime_info");
  });

  it("rejects a malformed native payload instead of passing it to the UI", async () => {
    const env = { isTauri: true, tauriPlatform: "linux" };
    for (const bad of [null, "linux", {}, { appVersion: "0.1.0" }, { appVersion: "0.1.0", platform: "beos" }]) {
      const client = createArthurClient(env, vi.fn<Invoke>().mockResolvedValue(bad));
      await expect(client.getRuntimeInfo()).rejects.toThrow("invalid runtime info");
    }
  });

  it("propagates native errors", async () => {
    const client = createArthurClient({ isTauri: true }, vi.fn<Invoke>().mockRejectedValue(new Error("ipc down")));
    await expect(client.getRuntimeInfo()).rejects.toThrow("ipc down");
  });
});

describe("sync status", () => {
  const active = { enabled: false, journal: "active", pairing: "unavailable", pairedDevices: 0, lastSyncAt: null } satisfies SyncStatus;
  const recovery = { enabled: false, journal: "recovery", recoveryReason: "start_failed", recoveredAt: "2026-11-09T09:00:00Z", pairing: "unavailable", pairedDevices: 0, lastSyncAt: null } satisfies SyncStatus;

  it.each([
    ["desktop", { isTauri: true, tauriPlatform: "linux" }],
    ["mobile", { isTauri: true, tauriPlatform: "android" }],
  ] as const)("reads the sync status over IPC for the %s client, with no arguments", async (_kind, env) => {
    for (const payload of [active, recovery]) {
      const call = vi.fn<Invoke>().mockResolvedValue(payload);
      await expect(createArthurClient(env, call).getSyncStatus()).resolves.toEqual(payload);
      expect(call).toHaveBeenCalledExactlyOnceWith("get_sync_status");
    }
  });

  it("rejects a malformed or inconsistent native payload", async () => {
    const env = { isTauri: true, tauriPlatform: "linux" };
    const bad = [
      null, "active", {}, { ...active, enabled: undefined }, { ...active, enabled: "yes" }, { ...active, journal: "broken" }, { ...active, pairing: "ready" }, { ...active, pairedDevices: -1 }, { ...active, pairedDevices: 1.5 },
      { ...active, lastSyncAt: "" }, { ...active, lastSyncAt: undefined },
      // a reason without recovery, recovery without a reason, an unknown reason, a recovery time without recovery
      { ...active, recoveryReason: "start_failed" }, { ...recovery, recoveryReason: undefined }, { ...recovery, recoveryReason: "disk on fire" }, { ...active, recoveredAt: "2026-11-09T09:00:00Z" },
    ];
    for (const payload of bad) {
      const client = createArthurClient(env, vi.fn<Invoke>().mockResolvedValue(payload));
      await expect(client.getSyncStatus()).rejects.toThrow("invalid sync status");
    }
  });

  it.each([
    ["desktop", { isTauri: true, tauriPlatform: "linux" }],
    ["mobile", { isTauri: true, tauriPlatform: "android" }],
  ] as const)("saves the sync switch over IPC for the %s client and returns the new status", async (_kind, env) => {
    for (const enabled of [true, false]) {
      const payload = { ...active, enabled };
      const call = vi.fn<Invoke>().mockResolvedValue(payload);
      await expect(createArthurClient(env, call).setSyncEnabled(enabled)).resolves.toEqual(payload);
      expect(call).toHaveBeenCalledExactlyOnceWith("set_sync_enabled", { enabled });
    }
  });

  it("sends a strict boolean and turns a native rejection into a SyncError with its code", async () => {
    const env = { isTauri: true, tauriPlatform: "linux" };
    const call = vi.fn<Invoke>().mockRejectedValue({ code: "journal_unavailable", message: "Arthur is not keeping its change record." });
    const client = createArthurClient(env, call);
    await expect(client.setSyncEnabled(true)).rejects.toMatchObject({ name: "SyncError", code: "journal_unavailable", message: "Arthur is not keeping its change record." });
    await expect(client.setSyncEnabled(true)).rejects.toBeInstanceOf(SyncError);
    // anything that is not a known error shape passes through untouched
    const other = createArthurClient(env, vi.fn<Invoke>().mockRejectedValue(new Error("ipc down")));
    await expect(other.setSyncEnabled(true)).rejects.toThrow("ipc down");
    const unknown = createArthurClient(env, vi.fn<Invoke>().mockRejectedValue({ code: "nope", message: "x" }));
    await expect(unknown.setSyncEnabled(false)).rejects.not.toBeInstanceOf(SyncError);
  });

  it("rejects a malformed answer to a change instead of passing it to the UI", async () => {
    const client = createArthurClient({ isTauri: true, tauriPlatform: "linux" }, vi.fn<Invoke>().mockResolvedValue({ journal: "active" }));
    await expect(client.setSyncEnabled(true)).rejects.toThrow("invalid sync status");
  });

  it("lets the preview client switch on only when its change record is running, and always off", async () => {
    const off = createPreviewClient({});
    await expect(off.setSyncEnabled(true)).rejects.toMatchObject({ code: "journal_unavailable" });
    const running = createPreviewClient({ syncStatus: active });
    await expect(running.setSyncEnabled(true)).resolves.toMatchObject({ enabled: true });
    await expect(running.getSyncStatus()).resolves.toMatchObject({ enabled: true });
    await expect(running.setSyncEnabled(false)).resolves.toMatchObject({ enabled: false });
  });

  it("reports the preview client's change log as off and starts a sync only through the manual calls", async () => {
    const client = createArthurClient({ isTauri: false });
    await expect(client.getSyncStatus()).resolves.toEqual({ enabled: false, journal: "off", pairing: "unavailable", pairedDevices: 0, lastSyncAt: null });
    // Sync starts only from a click: the status, the switch and the manual Sync now calls are all there is.
    expect(Object.keys(client).filter((name) => /sync/i.test(name)).sort()).toEqual(["clearSyncRun", "getSyncRun", "getSyncStatus", "setSyncEnabled", "startSync"]);
  });
});

const stored = { id: "0b8f3c1e-0000-4000-8000-000000000001", source: "text", content: "idea", createdAt: "2026-10-04T12:00:00.123456789Z", projectId: "00000000-0000-4000-8000-000000000001" };
const androidEnv = { isTauri: true, tauriPlatform: "android" };

describe("mobile client local persistence", () => {
  it("is selected on Android and persists through the native create_capture command", async () => {
    const call = vi.fn<Invoke>().mockResolvedValue(stored);
    const client = createArthurClient(androidEnv, call);
    expect(client.kind).toBe("mobile");

    await expect(client.createCapture({ source: "text", content: "idea" })).resolves.toEqual(stored);
    expect(call).toHaveBeenCalledExactlyOnceWith("create_capture", { input: { source: "text", content: "idea" } });
  });

  it("lists captures through the native list_captures command, preserving order", async () => {
    const second = { ...stored, id: "0b8f3c1e-0000-4000-8000-000000000002", content: "later" };
    const call = vi.fn<Invoke>().mockResolvedValue([second, stored]);
    const client = createArthurClient(androidEnv, call);

    await expect(client.listCaptures()).resolves.toEqual([second, stored]);
    expect(call).toHaveBeenCalledExactlyOnceWith("list_captures");
  });

  it("never sends caller-supplied identity or timestamps to the native layer", async () => {
    const call = vi.fn<Invoke>().mockResolvedValue(stored);
    const client = createArthurClient(androidEnv, call);
    const forged = { source: "text", content: "idea", id: "forged", createdAt: "1999-01-01T00:00:00Z" };

    await client.createCapture(forged as never);
    expect(call).toHaveBeenCalledWith("create_capture", { input: { source: "text", content: "idea" } });
  });

  it("rejects invalid input without calling the native layer", async () => {
    const call = vi.fn<Invoke>();
    const client = createArthurClient(androidEnv, call);

    for (const bad of [{ source: "text", content: "   " }, { source: "mind-reading", content: "x" }, { source: "text", content: "x".repeat(20_001) }]) {
      await expect(client.createCapture(bad as never)).rejects.toThrow("Invalid capture");
    }
    expect(call).not.toHaveBeenCalled();
  });

  it("fails safely on malformed native responses", async () => {
    const malformed = [null, "x", {}, { ...stored, source: "carrier-pigeon" }, { ...stored, createdAt: "yesterday" }, { ...stored, id: "" }];
    for (const bad of malformed) {
      const client = createArthurClient(androidEnv, vi.fn<Invoke>().mockResolvedValue(bad));
      await expect(client.createCapture({ source: "text", content: "idea" })).rejects.toThrow("invalid capture");
    }
    for (const bad of [null, {}, [stored, { ...stored, id: "" }], [{ nope: true }]]) {
      const client = createArthurClient(androidEnv, vi.fn<Invoke>().mockResolvedValue(bad));
      await expect(client.listCaptures()).rejects.toThrow("invalid capture list");
    }
  });

  it("propagates native storage errors", async () => {
    const client = createArthurClient(androidEnv, vi.fn<Invoke>().mockRejectedValue("capture database is unreadable"));
    await expect(client.listCaptures()).rejects.toBe("capture database is unreadable");
  });

  it("gives the desktop client the same capture commands", async () => {
    const call = vi.fn<Invoke>().mockResolvedValue([]);
    await createArthurClient({ isTauri: true, tauriPlatform: "linux" }, call).listCaptures();
    expect(call).toHaveBeenCalledWith("list_captures");
  });
});

describe("preview client captures", () => {
  it("starts empty, lists newest first, and assigns unique ids and timestamps itself", async () => {
    let n = 0;
    const client = createPreviewClient({ newId: () => `id-${++n}`, now: () => new Date(Date.UTC(2026, 9, 4, 12, 0, n)) });

    await expect(client.listCaptures()).resolves.toEqual([]);
    const a = await client.createCapture({ source: "text", content: "first" });
    const b = await client.createCapture({ source: "text", content: "second" });

    expect(a.id).not.toBe(b.id);
    expect((await client.listCaptures()).map((c) => c.content)).toEqual(["second", "first"]);
    expect(await client.listCaptures()).toEqual(await client.listCaptures());
  });

  it("validates input like the native store", async () => {
    const client = createPreviewClient();
    await expect(client.createCapture({ source: "text", content: " \n" })).rejects.toThrow("Invalid capture");
    await expect(client.listCaptures()).resolves.toEqual([]);
  });
});

const voiceCapture = { ...stored, id: "0b8f3c1e-0000-4000-8000-0000000000aa", source: "voice", content: "spoken words" };

describe("mobile client voice capture", () => {
  it("advertises voice capture, and the desktop client does not", () => {
    expect(createArthurClient(androidEnv).capabilities.voiceCapture).toBe(true);
    expect(createArthurClient({ isTauri: true, tauriPlatform: "linux" }).capabilities.voiceCapture).toBe(false);
  });

  it("reports the same typed native voice telemetry on iOS and Android", async () => {
    const snapshot = { phase: "recording", elapsedMs: 1325, level: 0.38 };
    const call = vi.fn<Invoke>().mockResolvedValue(snapshot);
    for (const platform of ["ios", "android"]) {
      const client = createArthurClient({ isTauri: true, tauriPlatform: platform }, call);
      expect(client.capabilities.voiceCapture).toBe(true);
      expect(client.capabilities.speechOutput).toBe(platform === "android");
      await expect(client.getVoiceStatus()).resolves.toEqual(snapshot);
    }
    expect(call.mock.calls).toEqual([["get_voice_status"], ["get_voice_status"]]);
    call.mockResolvedValue({ ...snapshot, level: 1.5 });
    await expect(createArthurClient(androidEnv, call).getVoiceStatus()).rejects.toThrow("invalid voice status");
  });

  it("drives the native voice commands and resolves with the persisted voice capture", async () => {
    const call = vi.fn<Invoke>().mockResolvedValueOnce(undefined).mockResolvedValueOnce(voiceCapture);
    const client = createArthurClient(androidEnv, call);

    await client.startVoiceCapture();
    await expect(client.finishVoiceCapture()).resolves.toEqual(voiceCapture);
    expect(call.mock.calls).toEqual([["start_voice_capture"], ["finish_voice_capture"]]);
  });

  it("cancels through the native layer", async () => {
    const call = vi.fn<Invoke>().mockResolvedValue(undefined);
    await createArthurClient(androidEnv, call).cancelVoiceCapture();
    expect(call).toHaveBeenCalledExactlyOnceWith("cancel_voice_capture");
  });

  it.each([
    ["microphone_permission_denied", "Microphone permission was denied."],
    ["stt_failed", "Could not reach the speech service."],
    ["empty_transcript", "No speech was recognised."],
  ] as const)("turns the native %s rejection into a typed VoiceCaptureError", async (code, message) => {
    const call = vi.fn<Invoke>().mockRejectedValue({ code, message });
    const client = createArthurClient(androidEnv, call);

    const failure = await client.startVoiceCapture().then(() => null, (error: unknown) => error);
    expect(failure).toBeInstanceOf(VoiceCaptureError);
    expect(failure).toMatchObject({ code, message });
    await expect(client.finishVoiceCapture()).rejects.toMatchObject({ code, message });
  });

  it("passes unrecognised native failures through unchanged", async () => {
    const client = createArthurClient(androidEnv, vi.fn<Invoke>().mockRejectedValue("boom"));
    await expect(client.startVoiceCapture()).rejects.toBe("boom");
  });

  it("only accepts a well-formed capture whose source is voice", async () => {
    for (const bad of [null, {}, { ...voiceCapture, source: "text" }, { ...voiceCapture, id: "" }, { ...voiceCapture, createdAt: "later" }]) {
      const client = createArthurClient(androidEnv, vi.fn<Invoke>().mockResolvedValue(bad));
      await expect(client.finishVoiceCapture()).rejects.toThrow("invalid voice capture");
    }
  });

  it("hands the native layer nothing but the command name: no paths, audio or credentials", async () => {
    const call = vi.fn<Invoke>().mockResolvedValue(voiceCapture);
    const client = createArthurClient(androidEnv, call);
    await client.startVoiceCapture();
    await client.finishVoiceCapture();
    await client.cancelVoiceCapture();
    expect(call.mock.calls.every((args) => args.length === 1)).toBe(true);
  });
});

describe("desktop client voice capture", () => {
  it("reports voice_unavailable without touching the native layer", async () => {
    const call = vi.fn<Invoke>();
    const client = createArthurClient({ isTauri: true, tauriPlatform: "linux" }, call);

    await expect(client.startVoiceCapture()).rejects.toMatchObject({ code: "voice_unavailable" });
    await expect(client.finishVoiceCapture()).rejects.toMatchObject({ code: "voice_unavailable" });
    await expect(client.cancelVoiceCapture()).resolves.toBeUndefined();
    expect(call).not.toHaveBeenCalled();
  });
});

describe("preview client voice capture", () => {
  it("records, transcribes and stores a voice capture next to text captures", async () => {
    const client = createPreviewClient({ voice: { transcript: () => "  hello from the mock \n" } });
    await client.createCapture({ source: "text", content: "typed" });

    await client.startVoiceCapture();
    const spoken = await client.finishVoiceCapture();

    expect(spoken).toMatchObject({ source: "voice", content: "hello from the mock" });
    expect((await client.listCaptures()).map((c) => c.source)).toEqual(["voice", "text"]);
  });

  it("enforces start/stop ordering", async () => {
    const client = createPreviewClient();
    await expect(client.finishVoiceCapture()).rejects.toMatchObject({ code: "not_recording" });
    await client.startVoiceCapture();
    await expect(client.startVoiceCapture()).rejects.toMatchObject({ code: "already_recording" });
    await client.finishVoiceCapture();
    await expect(client.finishVoiceCapture()).rejects.toMatchObject({ code: "not_recording" });
  });

  it("can simulate denial, provider failure and empty transcripts, and recovers afterwards", async () => {
    const denied = createPreviewClient({ voice: { startError: new VoiceCaptureError("microphone_permission_denied", "denied") } });
    await expect(denied.startVoiceCapture()).rejects.toMatchObject({ code: "microphone_permission_denied" });

    const offline = createPreviewClient({ voice: { finishError: new VoiceCaptureError("stt_failed", "offline") } });
    await offline.startVoiceCapture();
    await expect(offline.finishVoiceCapture()).rejects.toMatchObject({ code: "stt_failed" });
    await offline.startVoiceCapture();

    const silent = createPreviewClient({ voice: { transcript: () => "  " } });
    await silent.startVoiceCapture();
    await expect(silent.finishVoiceCapture()).rejects.toMatchObject({ code: "empty_transcript" });
    expect(await silent.listCaptures()).toEqual([]);
  });

  it("cancel discards the recording without storing anything", async () => {
    const client = createPreviewClient();
    await client.startVoiceCapture();
    await client.cancelVoiceCapture();
    await expect(client.finishVoiceCapture()).rejects.toMatchObject({ code: "not_recording" });
    expect(await client.listCaptures()).toEqual([]);
  });
});

const TEXT = "I want to improve the Arthur capture screen. Tomorrow I also need to email Ignatov.";
const knowledgeObject = {
  id: "0b8f3c1e-0000-4000-8000-0000000000bb",
  kind: "idea",
  title: "Improve capture screen",
  body: "Improve the Arthur capture screen.",
  createdAt: "2026-10-04T12:00:00.5Z",
  provenance: { captureId: stored.id, sourceStart: 10, sourceEnd: 44 },
  projectId: "00000000-0000-4000-8000-000000000001",
};

describe("distillation over IPC (mobile and desktop)", () => {
  it.each([
    ["mobile", androidEnv],
    ["desktop", { isTauri: true, tauriPlatform: "linux" }],
  ] as const)("the %s client calls the native commands with only a capture id", async (_kind, env) => {
    const call = vi.fn<Invoke>().mockResolvedValueOnce([knowledgeObject]).mockResolvedValueOnce([knowledgeObject]);
    const client = createArthurClient(env, call);

    await expect(client.distillCapture(stored.id)).resolves.toEqual([knowledgeObject]);
    await expect(client.listKnowledgeObjects()).resolves.toEqual([knowledgeObject]);

    expect(call.mock.calls).toEqual([["distill_capture", { captureId: stored.id }], ["list_knowledge_objects"]]);
  });

  it("rejects an empty capture id without calling the native layer", async () => {
    const call = vi.fn<Invoke>();
    await expect(createArthurClient(androidEnv, call).distillCapture("")).rejects.toThrow("Invalid capture id");
    expect(call).not.toHaveBeenCalled();
  });

  it.each([
    ["capture_not_found", "That capture no longer exists."],
    ["llm_failed", "Could not reach the language model."],
    ["llm_invalid_output", "The language model returned something that could not be trusted."],
    ["llm_not_configured", "The language model is not configured on this device."],
  ] as const)("turns the native %s rejection into a typed DistillationError", async (code, message) => {
    const client = createArthurClient(androidEnv, vi.fn<Invoke>().mockRejectedValue({ code, message }));
    const failure = await client.distillCapture(stored.id).then(() => null, (error: unknown) => error);
    expect(failure).toBeInstanceOf(DistillationError);
    expect(failure).toMatchObject({ code, message });
  });

  it("passes unrecognised native failures through unchanged", async () => {
    await expect(createArthurClient(androidEnv, vi.fn<Invoke>().mockRejectedValue("boom")).distillCapture(stored.id)).rejects.toBe("boom");
  });

  it("fails safely on malformed native responses, including broken provenance", async () => {
    const malformed = [
      null,
      {},
      [{}],
      [{ ...knowledgeObject, kind: "gizmo" }],
      [{ ...knowledgeObject, title: "  " }],
      [{ ...knowledgeObject, provenance: undefined }],
      [{ ...knowledgeObject, provenance: { ...knowledgeObject.provenance, sourceEnd: 10 } }],
      [{ ...knowledgeObject, provenance: { ...knowledgeObject.provenance, sourceStart: -1 } }],
      [{ ...knowledgeObject, provenance: { captureId: "", sourceStart: 0, sourceEnd: 3 } }],
      [knowledgeObject, { nope: true }],
    ];
    for (const bad of malformed) {
      const client = createArthurClient(androidEnv, vi.fn<Invoke>().mockResolvedValue(bad));
      await expect(client.distillCapture(stored.id)).rejects.toThrow("invalid knowledge objects");
      await expect(client.listKnowledgeObjects()).rejects.toThrow("invalid knowledge objects");
    }
  });
});

describe("preview client distillation", () => {
  async function withCapture(content: string, options = {}) {
    let n = 0;
    const client = createPreviewClient({ newId: () => `id-${++n}`, now: () => new Date(Date.UTC(2026, 9, 4, 12, 0, n)), ...options });
    return { client, capture: await client.createCapture({ source: "text", content }) };
  }

  it("turns a capture into objects whose provenance resolves to the raw text, in reading order", async () => {
    const { client, capture } = await withCapture(TEXT, {
      distillation: {
        candidates: () => [
          { kind: "task", title: "Email Ignatov", body: "Email Ignatov.", evidence: "email Ignatov" },
          { kind: "idea", title: "Improve capture screen", body: "Improve it.", evidence: "improve the Arthur capture screen" },
        ],
      },
    });

    const objects = await client.distillCapture(capture.id);

    expect(objects.map((o) => o.kind)).toEqual(["idea", "task"]);
    const characters = [...TEXT];
    for (const object of objects) {
      expect(object.provenance.captureId).toBe(capture.id);
      const { sourceStart, sourceEnd } = object.provenance;
      expect(characters.slice(sourceStart, sourceEnd).join("")).toBe(object.kind === "idea" ? "improve the Arthur capture screen" : "email Ignatov");
    }
    expect(await client.listKnowledgeObjects()).toEqual(objects);
  });

  it("distilling twice returns the same set and never duplicates", async () => {
    const { client, capture } = await withCapture(TEXT);
    const first = await client.distillCapture(capture.id);
    expect(await client.distillCapture(capture.id)).toEqual(first);
    expect(await client.listKnowledgeObjects()).toHaveLength(first.length);
  });

  it("reports an unknown capture, a provider failure that can be retried, and untrustworthy evidence", async () => {
    const { client, capture } = await withCapture(TEXT, { distillation: { error: new DistillationError("llm_failed", "offline"), once: true } });
    await expect(client.distillCapture("nope")).rejects.toMatchObject({ code: "capture_not_found" });
    await expect(client.distillCapture(capture.id)).rejects.toMatchObject({ code: "llm_failed" });
    expect(await client.listKnowledgeObjects()).toEqual([]);
    await expect(client.distillCapture(capture.id)).resolves.toHaveLength(1);

    const bad = await withCapture(TEXT, { distillation: { candidates: () => [{ kind: "note" as const, title: "x", body: "x", evidence: "never said this" }] } });
    await expect(bad.client.distillCapture(bad.capture.id)).rejects.toMatchObject({ code: "llm_invalid_output" });
    expect(await bad.client.listKnowledgeObjects()).toEqual([]);
  });

  it("lists the newest distillation first", async () => {
    const { client, capture: first } = await withCapture("alpha beta");
    const second = await client.createCapture({ source: "voice", content: "gamma delta" });
    await client.distillCapture(first.id);
    await client.distillCapture(second.id);
    expect((await client.listKnowledgeObjects()).map((o) => o.provenance.captureId)).toEqual([second.id, first.id]);
  });
});

describe("add a device", () => {
  const env = { isTauri: true, tauriPlatform: "linux" };
  const waiting = { state: "waiting", code: "ARTHUR1:00", secondsLeft: 300 };
  const asking = { state: "approval", code: "ARTHUR1:00", secondsLeft: 100, pending: { name: "Phone", fingerprint: "AB12" } };

  it("calls the four commands with exactly their arguments", async () => {
    const call = vi.fn<Invoke>().mockResolvedValue(waiting);
    const client = createArthurClient(env, call);
    await expect(client.startPairing()).resolves.toEqual(waiting);
    expect(call).toHaveBeenLastCalledWith("start_pairing");
    await client.getPairingStatus();
    expect(call).toHaveBeenLastCalledWith("get_pairing_status");
    await client.cancelPairing();
    expect(call).toHaveBeenLastCalledWith("cancel_pairing");
    call.mockResolvedValue({ state: "paired" });
    await client.decidePairing(true);
    expect(call).toHaveBeenLastCalledWith("decide_pairing", { approve: true });
    await client.decidePairing(false);
    expect(call).toHaveBeenLastCalledWith("decide_pairing", { approve: false });
  });

  it("accepts the approval state and rejects payloads that contradict their state", async () => {
    await expect(createArthurClient(env, vi.fn<Invoke>().mockResolvedValue(asking)).getPairingStatus()).resolves.toEqual(asking);
    for (const bad of [
      { state: "waiting" },
      { state: "idle", code: "ARTHUR1:00" },
      { state: "approval", code: "ARTHUR1:00", secondsLeft: 1 },
      { state: "approval", code: "ARTHUR1:00", secondsLeft: 1, pending: { name: "x", fingerprint: "" } },
      { state: "paired", pending: { name: "x", fingerprint: "AB12" } },
      { state: "nonsense" },
      null,
    ]) {
      await expect(createArthurClient(env, vi.fn<Invoke>().mockResolvedValue(bad)).getPairingStatus()).rejects.toThrow("invalid pairing payload");
    }
  });

  it("turns a native rejection into a PairingError and passes anything else through", async () => {
    const rejected = createArthurClient(env, vi.fn<Invoke>().mockRejectedValue({ code: "sync_off", message: "Turn it on." }));
    await expect(rejected.startPairing()).rejects.toMatchObject({ name: "PairingError", code: "sync_off", message: "Turn it on." });
    await expect(rejected.startPairing()).rejects.toBeInstanceOf(PairingError);
    const other = createArthurClient(env, vi.fn<Invoke>().mockRejectedValue(new Error("ipc down")));
    await expect(other.decidePairing(true)).rejects.toThrow("ipc down");
  });
});

describe("join another device", () => {
  const env = { isTauri: true, tauriPlatform: "android" };

  it("calls the three commands with exactly their arguments", async () => {
    const call = vi.fn<Invoke>().mockResolvedValue({ state: "connecting" });
    const client = createArthurClient(env, call);
    await expect(client.joinPairing("ARTHUR1:00", "My phone")).resolves.toEqual({ state: "connecting" });
    expect(call).toHaveBeenLastCalledWith("join_pairing", { code: "ARTHUR1:00", name: "My phone" });
    await client.getJoinStatus();
    expect(call).toHaveBeenLastCalledWith("get_join_status");
    await client.cancelJoin();
    expect(call).toHaveBeenLastCalledWith("cancel_join");
  });

  it("accepts a failure only with its reason and rejects payloads that contradict their state", async () => {
    const failed = { state: "failed", reason: "unreachable" };
    await expect(createArthurClient(env, vi.fn<Invoke>().mockResolvedValue(failed)).getJoinStatus()).resolves.toEqual(failed);
    for (const bad of [{ state: "failed" }, { state: "failed", reason: "x" }, { state: "paired", reason: "other" }, { state: "waiting" }, null]) {
      await expect(createArthurClient(env, vi.fn<Invoke>().mockResolvedValue(bad)).getJoinStatus()).rejects.toThrow("invalid join payload");
    }
  });

  it("turns a native rejection into a PairingError", async () => {
    const rejected = createArthurClient(env, vi.fn<Invoke>().mockRejectedValue({ code: "invalid_code", message: "That code is not valid." }));
    await expect(rejected.joinPairing("x", "y")).rejects.toMatchObject({ name: "PairingError", code: "invalid_code" });
  });
});

describe("pairing camera", () => {
  it.each(["android", "ios"])("requests access and scans only QR codes on %s", async (tauriPlatform) => {
    const call = vi.fn<Invoke>()
      .mockResolvedValueOnce({ camera: "granted" })
      .mockResolvedValueOnce({ format: "QR_CODE", content: "ARTHUR1:00" })
      .mockResolvedValueOnce(null);
    const scanner = createArthurClient({ isTauri: true, tauriPlatform }, call).pairingScanner!;

    await expect(scanner.requestPermission()).resolves.toBe(true);
    await expect(scanner.scan()).resolves.toBe("ARTHUR1:00");
    await scanner.cancel();
    expect(call.mock.calls).toEqual([
      ["plugin:barcode-scanner|request_permissions"],
      ["plugin:barcode-scanner|scan", { windowed: true, formats: ["QR_CODE"] }],
      ["plugin:barcode-scanner|cancel"],
    ]);
  });
});

describe("graph embedding modes", () => {
  it("only requires the OpenAI embedding credential for a cloud project", async () => {
    const call = vi.fn<Invoke>()
      .mockResolvedValueOnce({ embeddingMode: "local", openaiConfigured: false, drexConfigured: true, languageProviderConfigured: true })
      .mockResolvedValueOnce({ embeddingMode: "cloud", openaiConfigured: false, drexConfigured: true, languageProviderConfigured: true });
    const client = createArthurClient({ isTauri: true, tauriPlatform: "macos" }, call);
    expect(await client.getGraphProcessing("local-project")).toMatchObject({ embeddingProviderConfigured: true, credentialsMissing: false });
    expect(await client.getGraphProcessing("cloud-project")).toMatchObject({ embeddingProviderConfigured: false, credentialsMissing: true });
  });
});

describe("paired devices", () => {
  const env = { isTauri: true, tauriPlatform: "linux" };
  const list = { listening: "on", receivedUsed: 12, receivedLimit: 2000, devices: [{ fingerprint: "ab12 cd34 ef56 7890", thisDevice: true }, { fingerprint: "1111 2222 3333 4444", name: "Pixel phone", thisDevice: false, address: "192.168.1.7" }] };

  it("calls the two commands with exactly their arguments", async () => {
    const call = vi.fn<Invoke>().mockResolvedValue(list);
    const client = createArthurClient(env, call);
    await expect(client.listPairedDevices()).resolves.toEqual(list);
    expect(call).toHaveBeenLastCalledWith("list_paired_devices");
    call.mockResolvedValue({ result: "ok", millis: 12 });
    await expect(client.testConnection("1111 2222 3333 4444")).resolves.toEqual({ result: "ok", millis: 12 });
    expect(call).toHaveBeenLastCalledWith("test_connection", { fingerprint: "1111 2222 3333 4444" });
  });

  it.each(["windows", "macos", "android"])("removes a paired device over IPC on %s", async (tauriPlatform) => {
    const call = vi.fn<Invoke>().mockResolvedValue(null);
    const client = createArthurClient({ isTauri: true, tauriPlatform }, call);
    await expect(client.removePairedDevice("1111 2222 3333 4444")).resolves.toBeUndefined();
    expect(call).toHaveBeenLastCalledWith("remove_paired_device", { fingerprint: "1111 2222 3333 4444" });
  });

  it.each(["windows", "macos", "android"])("reconnects a removed device over IPC on %s", async (tauriPlatform) => {
    const call = vi.fn<Invoke>().mockResolvedValue(null);
    const client = createArthurClient({ isTauri: true, tauriPlatform }, call);
    await expect(client.reconnectPairedDevice("1111 2222 3333 4444")).resolves.toBeUndefined();
    expect(call).toHaveBeenLastCalledWith("reconnect_paired_device", { fingerprint: "1111 2222 3333 4444" });
  });

  it("understands removed devices and refuses a malformed list of them", async () => {
    const removed = [{ fingerprint: "5555 6666 7777 8888", name: "Old tablet" }, { fingerprint: "9999 aaaa bbbb cccc" }];
    const call = vi.fn<Invoke>().mockResolvedValue({ ...list, removed });
    const client = createArthurClient(env, call);
    await expect(client.listPairedDevices()).resolves.toEqual({ ...list, removed });
    call.mockResolvedValue({ ...list, removed: [{ name: "No fingerprint" }] });
    await expect(client.listPairedDevices()).rejects.toThrow(/invalid paired devices/);
    call.mockResolvedValue({ ...list, removed: "none" });
    await expect(client.listPairedDevices()).rejects.toThrow(/invalid paired devices/);
  });

  it("sends a typed address and understands the answer", async () => {
    const call = vi.fn<Invoke>().mockResolvedValue({ saved: true });
    const client = createArthurClient(env, call);
    await expect(client.setPeerAddress("1111 2222 3333 4444", "192.168.1.20")).resolves.toEqual({ saved: true });
    expect(call).toHaveBeenLastCalledWith("set_peer_address", { fingerprint: "1111 2222 3333 4444", address: "192.168.1.20" });
    call.mockResolvedValue({ saved: false, reason: "invalid_address" });
    await expect(client.setPeerAddress("x", "8.8.8.8")).resolves.toEqual({ saved: false, reason: "invalid_address" });
    for (const bad of [null, {}, { saved: "yes" }, { saved: true, reason: "other" }, { saved: false }, { saved: false, reason: "x" }]) {
      await expect(createArthurClient(env, vi.fn<Invoke>().mockResolvedValue(bad)).setPeerAddress("x", "y")).rejects.toThrow("invalid address payload");
    }
  });

  it("rejects payloads that do not fit the contract", async () => {
    for (const bad of [null, {}, { listening: "maybe", devices: [] }, { listening: "on", devices: [{ fingerprint: "", thisDevice: true }] }, { listening: "on", devices: [{ fingerprint: "ab12", thisDevice: "yes" }] }, { listening: "on" }, { listening: "on", devices: [], receivedLimit: 2000 }, { listening: "on", devices: [], receivedUsed: -1, receivedLimit: 2000 }, { listening: "on", devices: [], receivedUsed: 1.5, receivedLimit: 2000 }]) {
      await expect(createArthurClient(env, vi.fn<Invoke>().mockResolvedValue(bad)).listPairedDevices()).rejects.toThrow("invalid paired devices payload");
    }
    for (const bad of [null, { result: "ok" }, { result: "ok", millis: -1 }, { result: "ok", millis: 1, reason: "other" }, { result: "failed" }, { result: "failed", reason: "x" }, { result: "failed", reason: "other", millis: 1 }, { result: "maybe" }]) {
      await expect(createArthurClient(env, vi.fn<Invoke>().mockResolvedValue(bad)).testConnection("x")).rejects.toThrow("invalid connection test payload");
    }
    await expect(createArthurClient(env, vi.fn<Invoke>().mockResolvedValue({ result: "failed", reason: "unreachable" })).testConnection("x")).resolves.toEqual({ result: "failed", reason: "unreachable" });
  });
});

describe("sync now", () => {
  const env = { isTauri: true, tauriPlatform: "linux" };

  it("calls the three commands with exactly their arguments", async () => {
    const call = vi.fn<Invoke>().mockResolvedValue({ state: "running" });
    const client = createArthurClient(env, call);
    await expect(client.startSync("1111 2222 3333 4444")).resolves.toEqual({ state: "running" });
    expect(call).toHaveBeenLastCalledWith("start_sync", { fingerprint: "1111 2222 3333 4444" });
    await client.getSyncRun();
    expect(call).toHaveBeenLastCalledWith("get_sync_run");
    await client.clearSyncRun();
    expect(call).toHaveBeenLastCalledWith("clear_sync_run");
  });

  it("accepts a result only with the fields its state allows", async () => {
    const done = { state: "done", received: 2, sent: 1, needsAttention: false };
    const failed = { state: "failed", reason: "unreachable" };
    await expect(createArthurClient(env, vi.fn<Invoke>().mockResolvedValue(done)).getSyncRun()).resolves.toEqual(done);
    await expect(createArthurClient(env, vi.fn<Invoke>().mockResolvedValue(failed)).getSyncRun()).resolves.toEqual(failed);
    for (const bad of [null, {}, { state: "running", received: 1 }, { state: "idle", reason: "other" }, { state: "done" }, { state: "done", received: -1, sent: 0, needsAttention: false }, { state: "done", received: 1, sent: 0 }, { state: "failed" }, { state: "failed", reason: "x" }, { state: "failed", reason: "other", received: 1 }]) {
      await expect(createArthurClient(env, vi.fn<Invoke>().mockResolvedValue(bad)).getSyncRun()).rejects.toThrow("invalid sync payload");
    }
  });
});
