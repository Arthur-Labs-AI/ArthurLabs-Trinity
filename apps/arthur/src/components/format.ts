
import { getLanguage, translate } from "../i18n";/** Time wording. Pure and clock-injectable so it can be tested without a real "now". */

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

/** Dates follow the chosen interface language; English keeps the system's own date order. */
const dateLocale = (): string | undefined => (getLanguage() === "bg" ? "bg-BG" : undefined);

const startOfDay = (date: Date): number => new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime();

/** "just now", "34 min ago", "2 h ago", "Yesterday", "3 d ago", then a short date. */
export function relativeAge(iso: string, now: Date = new Date()): string {
  const then = new Date(iso);
  if (Number.isNaN(then.getTime())) return "";
  const diff = now.getTime() - then.getTime();
  if (diff < MINUTE) return translate("just now");
  if (diff < HOUR) return translate("{p0} min ago", { p0: Math.floor(diff / MINUTE) });
  if (diff < DAY && startOfDay(then) === startOfDay(now)) return translate("{p0} h ago", { p0: Math.floor(diff / HOUR) });
  const days = Math.round((startOfDay(now) - startOfDay(then)) / DAY);
  if (days === 1) return translate("Yesterday");
  if (days < 7) return translate("{days} d ago", { days: days });
  return then.toLocaleDateString(dateLocale(), { day: "numeric", month: "short" });
}

/** Group heading for a day: "Today", "Yesterday", or a weekday and date. */
export function dayLabel(iso: string, now: Date = new Date()): string {
  const then = new Date(iso);
  if (Number.isNaN(then.getTime())) return "";
  const days = Math.round((startOfDay(now) - startOfDay(then)) / DAY);
  if (days === 0) return translate("Today");
  if (days === 1) return translate("Yesterday");
  return then.toLocaleDateString(dateLocale(), { weekday: "short", day: "numeric", month: "short" });
}

export function isSameDay(a: string, b: Date = new Date()): boolean {
  const then = new Date(a);
  return !Number.isNaN(then.getTime()) && startOfDay(then) === startOfDay(b);
}

/** "14:32" in the user's locale. */
export function formatClock(iso: string): string {
  const then = new Date(iso);
  return Number.isNaN(then.getTime()) ? "" : then.toLocaleTimeString(dateLocale(), { hour: "2-digit", minute: "2-digit" });
}

/** "Fri 2 Oct, 14:32" in the user's locale. */
export function formatMoment(iso: string): string {
  const then = new Date(iso);
  if (Number.isNaN(then.getTime())) return iso;
  return `${then.toLocaleDateString(dateLocale(), { weekday: "short", day: "numeric", month: "short" })}, ${then.toLocaleTimeString(dateLocale(), { hour: "2-digit", minute: "2-digit" })}`;
}
