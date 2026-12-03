/**
 * Contracts returned by an Arthur host to the product UI.
 *
 * Today the host is the native Tauri shell (IPC); later it also covers the
 * Home Node API. Payloads that cross a process boundary arrive as untyped JSON,
 * so each one ships with a runtime guard.
 */

export const ARTHUR_PLATFORMS = ["linux", "windows", "android", "macos", "ios", "unknown"] as const;

export type ArthurPlatform = (typeof ARTHUR_PLATFORMS)[number];

export function isArthurPlatform(value: unknown): value is ArthurPlatform {
  return typeof value === "string" && (ARTHUR_PLATFORMS as readonly string[]).includes(value);
}

export interface RuntimeInfo {
  /** Version of the native application shell. */
  appVersion: string;
  /** Operating system the native layer is running on. */
  platform: ArthurPlatform;
}

/** Whether the local change log that sync will replicate is recording writes. */
export const JOURNAL_STATES = ["active", "recovery", "off"] as const;
export type JournalState = (typeof JOURNAL_STATES)[number];

/** Why the change log is off. A coarse code, never an internal error message. */
export const SYNC_RECOVERY_REASONS = ["start_failed", "write_refused", "unknown"] as const;
export type SyncRecoveryReason = (typeof SYNC_RECOVERY_REASONS)[number];

/** Whether this device can add another one right now (sync is on, the change record is running, and the system supports it). */
export const SYNC_PAIRING_STATES = ["unavailable", "available"] as const;
export type SyncPairingState = (typeof SYNC_PAIRING_STATES)[number];

/**
 * What the app can truthfully say about sync today. Capture, recall and editing never depend on it:
 * in "recovery" the change log failed and the app keeps working without it.
 */
export interface SyncStatus {
  /** The saved switch. Off until a person turns it on. */
  enabled: boolean;
  journal: JournalState;
  /** Present only when `journal` is "recovery". */
  recoveryReason?: SyncRecoveryReason;
  /** When the change log was turned off (RFC 3339); present only when `journal` is "recovery". */
  recoveredAt?: string;
  pairing: SyncPairingState;
  pairedDevices: number;
  /** `null` until a sync has happened. */
  lastSyncAt: string | null;
}

/** Why a sync setting could not be changed. */
export const SYNC_ERROR_CODES = ["journal_unavailable", "not_saved"] as const;
export type SyncErrorCode = (typeof SYNC_ERROR_CODES)[number];

/** The native layer rejects with `{ code, message }`; `message` is safe to show. */
export function isSyncErrorPayload(value: unknown): value is { code: SyncErrorCode; message: string } {
  if (typeof value !== "object" || value === null) return false;
  const c = value as Record<string, unknown>;
  return typeof c.code === "string" && (SYNC_ERROR_CODES as readonly string[]).includes(c.code) && typeof c.message === "string";
}

/** Adding a device from this one. The code is shown only while the invitation is live. */
export const PAIRING_PHASES = ["idle", "waiting", "approval", "paired", "rejected", "expired", "cancelled", "closed"] as const;
export type PairingPhase = (typeof PAIRING_PHASES)[number];

/** The device that is asking to join. `name` is whatever that device calls itself: untrusted text. */
export interface PairingPending {
  name: string;
  /** A short fingerprint of the new device's key. */
  fingerprint: string;
}

export interface PairingView {
  state: PairingPhase;
  /** The invitation to enter on the new device; present only while `state` is "waiting" or "approval". */
  code?: string;
  secondsLeft?: number;
  /** Present only while `state` is "approval". */
  pending?: PairingPending;
}

/** Joining a group of devices from this device with a pasted code. */
export const JOIN_PHASES = ["idle", "connecting", "paired", "rejected", "cancelled", "failed"] as const;
export type JoinPhase = (typeof JOIN_PHASES)[number];
export const JOIN_REASONS = ["unreachable", "trust", "expired", "other"] as const;
export type JoinReason = (typeof JOIN_REASONS)[number];

export interface JoinView {
  state: JoinPhase;
  /** Present only while `state` is "failed". */
  reason?: JoinReason;
}

export function isJoinView(value: unknown): value is JoinView {
  if (typeof value !== "object" || value === null) return false;
  const c = value as Record<string, unknown>;
  if (!(JOIN_PHASES as readonly unknown[]).includes(c.state)) return false;
  return c.state === "failed" ? (JOIN_REASONS as readonly unknown[]).includes(c.reason) : c.reason === undefined;
}

/** The devices this one is paired with, this device first. `fingerprint` is what a person compares across devices. */
export const LISTEN_STATES = ["off", "on", "unavailable"] as const;
export type ListenState = (typeof LISTEN_STATES)[number];

export interface PairedDevice {
  /** Sixteen hex digits of the device key's id, in groups of four. */
  fingerprint: string;
  /** The name the device gave itself, if this device was told it. Untrusted text. */
  name?: string;
  thisDevice: boolean;
  /** For another device: where it was last seen on the network. For this device: its own address on the local network. */
  address?: string;
}

/** A device this one removed. Its membership was not changed, so it can be reconnected. */
export interface RemovedDevice {
  fingerprint: string;
  name?: string;
}

export interface PairedDevicesView {
  listening: ListenState;
  devices: PairedDevice[];
  /** Devices removed on this one; absent when there are none. */
  removed?: RemovedDevice[];
  /** Received items this device keeps, and how many it can keep in all (a device that reaches it can no longer receive). */
  receivedUsed: number;
  receivedLimit: number;
}

export const TEST_REASONS = ["sync_off", "no_address", "unreachable", "not_trusted", "timeout", "not_paired", "other"] as const;
export type TestReason = (typeof TEST_REASONS)[number];

export interface ConnectionTest {
  result: "ok" | "failed";
  /** The round trip time; present only when `result` is "ok". */
  millis?: number;
  /** Present only when `result` is "failed". */
  reason?: TestReason;
}

/** One manual sync with one paired device. */
export const SYNC_RUN_STATES = ["idle", "running", "done", "failed"] as const;
export type SyncRunState = (typeof SYNC_RUN_STATES)[number];
export const SYNC_RUN_FAILURES = ["sync_off", "not_paired", "no_address", "unreachable", "not_trusted", "too_large", "other"] as const;
export type SyncRunFailure = (typeof SYNC_RUN_FAILURES)[number];

export interface SyncRun {
  state: SyncRunState;
  /** Present only when `state` is "failed". */
  reason?: SyncRunFailure;
  /** New items that arrived on this device; present only when `state` is "done". */
  received?: number;
  /** Items this device offered to the other one; present only when `state` is "done". */
  sent?: number;
  /** Something needs a look, for example a conflict kept as a branch; present only when `state` is "done". */
  needsAttention?: boolean;
}

export function isSyncRun(value: unknown): value is SyncRun {
  if (typeof value !== "object" || value === null) return false;
  const c = value as Record<string, unknown>;
  if (!(SYNC_RUN_STATES as readonly unknown[]).includes(c.state)) return false;
  const count = (n: unknown) => Number.isInteger(n) && (n as number) >= 0;
  if (c.state === "done") return count(c.received) && count(c.sent) && typeof c.needsAttention === "boolean" && c.reason === undefined;
  if (c.state === "failed") return (SYNC_RUN_FAILURES as readonly unknown[]).includes(c.reason) && c.received === undefined && c.sent === undefined && c.needsAttention === undefined;
  return c.reason === undefined && c.received === undefined && c.sent === undefined && c.needsAttention === undefined;
}

export const ADDRESS_PROBLEMS = ["invalid_address", "not_paired"] as const;
export type AddressProblem = (typeof ADDRESS_PROBLEMS)[number];

/** The answer to typing in a paired device's address by hand. */
export interface AddressSaved {
  saved: boolean;
  /** Present only when `saved` is false. */
  reason?: AddressProblem;
}

export function isAddressSaved(value: unknown): value is AddressSaved {
  if (typeof value !== "object" || value === null) return false;
  const c = value as Record<string, unknown>;
  if (typeof c.saved !== "boolean") return false;
  return c.saved ? c.reason === undefined : (ADDRESS_PROBLEMS as readonly unknown[]).includes(c.reason);
}

export function isPairedDevicesView(value: unknown): value is PairedDevicesView {
  if (typeof value !== "object" || value === null) return false;
  const c = value as Record<string, unknown>;
  if (!(LISTEN_STATES as readonly unknown[]).includes(c.listening) || !Array.isArray(c.devices)) return false;
  if (!Number.isInteger(c.receivedUsed) || (c.receivedUsed as number) < 0 || !Number.isInteger(c.receivedLimit) || (c.receivedLimit as number) < 0) return false;
  if (c.removed !== undefined && !(Array.isArray(c.removed) && c.removed.every((d: unknown) => {
    if (typeof d !== "object" || d === null) return false;
    const e = d as Record<string, unknown>;
    return typeof e.fingerprint === "string" && e.fingerprint.length > 0 && (e.name === undefined || typeof e.name === "string");
  }))) return false;
  return c.devices.every((d: unknown) => {
    if (typeof d !== "object" || d === null) return false;
    const e = d as Record<string, unknown>;
    return (
      typeof e.fingerprint === "string" &&
      e.fingerprint.length > 0 &&
      typeof e.thisDevice === "boolean" &&
      (e.name === undefined || typeof e.name === "string") &&
      (e.address === undefined || typeof e.address === "string")
    );
  });
}

export function isConnectionTest(value: unknown): value is ConnectionTest {
  if (typeof value !== "object" || value === null) return false;
  const c = value as Record<string, unknown>;
  if (c.result === "ok") return Number.isInteger(c.millis) && (c.millis as number) >= 0 && c.reason === undefined;
  if (c.result === "failed") return (TEST_REASONS as readonly unknown[]).includes(c.reason) && c.millis === undefined;
  return false;
}

export const PAIRING_ERROR_CODES = ["sync_off", "no_address", "already_running", "not_admin", "nothing_to_approve", "failed", "unavailable", "invalid_code", "name_needed", "already_paired", "journal_off", "invitation_limit", "locked"] as const;
export type PairingErrorCode = (typeof PAIRING_ERROR_CODES)[number];

/** The native layer rejects with `{ code, message }`; `message` is safe to show. */
export function isPairingErrorPayload(value: unknown): value is { code: PairingErrorCode; message: string } {
  if (typeof value !== "object" || value === null) return false;
  const c = value as Record<string, unknown>;
  return typeof c.code === "string" && (PAIRING_ERROR_CODES as readonly string[]).includes(c.code) && typeof c.message === "string";
}

const oneOf = <T extends string>(allowed: readonly T[], value: unknown): value is T => typeof value === "string" && (allowed as readonly string[]).includes(value);

export function isSyncStatus(value: unknown): value is SyncStatus {
  if (typeof value !== "object" || value === null) return false;
  const c = value as Record<string, unknown>;
  const recovering = c.journal === "recovery";
  return (
    typeof c.enabled === "boolean" &&
    oneOf(JOURNAL_STATES, c.journal) &&
    oneOf(SYNC_PAIRING_STATES, c.pairing) &&
    Number.isInteger(c.pairedDevices) &&
    (c.pairedDevices as number) >= 0 &&
    (c.lastSyncAt === null || (typeof c.lastSyncAt === "string" && c.lastSyncAt.length > 0)) &&
    (recovering ? oneOf(SYNC_RECOVERY_REASONS, c.recoveryReason) : c.recoveryReason === undefined) &&
    (c.recoveredAt === undefined ? true : recovering && typeof c.recoveredAt === "string" && c.recoveredAt.length > 0)
  );
}

export function isPairingView(value: unknown): value is PairingView {
  if (typeof value !== "object" || value === null) return false;
  const c = value as Record<string, unknown>;
  if (!oneOf(PAIRING_PHASES, c.state)) return false;
  const live = c.state === "waiting" || c.state === "approval";
  const pending = c.pending as Record<string, unknown> | undefined;
  return (
    (live ? typeof c.code === "string" && c.code.length > 0 : c.code === undefined) &&
    (live ? Number.isInteger(c.secondsLeft) && (c.secondsLeft as number) >= 0 : c.secondsLeft === undefined) &&
    (c.state === "approval"
      ? typeof pending === "object" && pending !== null && typeof pending.name === "string" && typeof pending.fingerprint === "string" && pending.fingerprint.length > 0
      : pending === undefined)
  );
}

export function isRuntimeInfo(value: unknown): value is RuntimeInfo {
  if (typeof value !== "object" || value === null) return false;
  const candidate = value as Record<string, unknown>;
  return (
    typeof candidate.appVersion === "string" &&
    candidate.appVersion.length > 0 &&
    isArthurPlatform(candidate.platform)
  );
}
