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

/** Pairing a second device is not available in this build. */
export const SYNC_PAIRING_STATES = ["unavailable"] as const;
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

export function isRuntimeInfo(value: unknown): value is RuntimeInfo {
  if (typeof value !== "object" || value === null) return false;
  const candidate = value as Record<string, unknown>;
  return (
    typeof candidate.appVersion === "string" &&
    candidate.appVersion.length > 0 &&
    isArthurPlatform(candidate.platform)
  );
}
