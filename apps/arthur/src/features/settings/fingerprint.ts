/**
 * A key fingerprint in groups of four capital letters and digits, easier to compare by eye on two devices. It is
 * safe to pass one that already has spaces (the native layer groups it too).
 */
export const groupFingerprint = (fingerprint: string): string =>
  fingerprint
    .replace(/\s+/g, "")
    .toUpperCase()
    .replace(/(.{4})/g, "$1 ")
    .trim();
