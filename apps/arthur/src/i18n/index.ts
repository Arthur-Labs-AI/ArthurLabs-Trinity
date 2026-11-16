import { useSyncExternalStore } from "react";
import { bg } from "./bg";

/**
 * Interface language. English is the source language: every user-visible string is written in English at the
 * call site, `t("English text")`, and the dictionary maps that exact text to its translation. A string with no
 * entry shows in English, so a missing translation can never blank the screen.
 *
 * The choice is a per-device preference (like the theme), kept in localStorage and never sent to the client.
 */
export type Language = "en" | "bg";

export const LANGUAGE_KEY = "arthur.language";
export const LANGUAGES: { value: Language; label: string }[] = [
  { value: "en", label: "English" },
  { value: "bg", label: "Български" },
];

const DICTIONARIES: Record<Language, Readonly<Record<string, string>>> = { en: {}, bg };

function readStored(): Language {
  try {
    const stored = window.localStorage.getItem(LANGUAGE_KEY);
    return stored === "bg" || stored === "en" ? stored : "en";
  } catch {
    return "en";
  }
}

let current: Language = typeof window === "undefined" ? "en" : readStored();
const listeners = new Set<() => void>();

export function getLanguage(): Language {
  return current;
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** Switches the language, remembers it and re-renders every component that uses `useT`. */
export function setLanguage(next: Language): void {
  current = next;
  try {
    window.localStorage.setItem(LANGUAGE_KEY, next);
  } catch {
    // The preference just won't persist; the choice still applies for this session.
  }
  applyDocumentLanguage();
  for (const listener of listeners) listener();
}

/** Keeps `<html lang>` right for screen readers and hyphenation. */
export function applyDocumentLanguage(): void {
  if (typeof document !== "undefined") document.documentElement.lang = current;
}

export type Vars = Record<string, string | number>;

/** Translates `text` and fills `{name}` placeholders from `vars`. */
export function translate(text: string, vars?: Vars, language: Language = current): string {
  const template = DICTIONARIES[language][text] ?? text;
  if (vars === undefined) return template;
  return template.replace(/\{(\w+)\}/g, (whole, name: string) => (name in vars ? String(vars[name]) : whole));
}

export type TFunction = (text: string, vars?: Vars) => string;

const t: TFunction = (text, vars) => translate(text, vars);

/**
 * The translator for React components. Calling it subscribes the component to language changes, so switching
 * the language updates the screen without a reload. Outside React (a plain module), use `translate`.
 */
export function useT(): TFunction {
  useSyncExternalStore(subscribe, getLanguage, getLanguage);
  return t;
}

/** Bulgarian has one plural form for counts in these strings: pick by `n === 1`. */
export function plural(n: number, one: string, many: string): string {
  return n === 1 ? one : many;
}

/**
 * Marks English text that sits in a module-level table (so it can't be translated when the module loads).
 * It returns the text unchanged; translate it where it is shown: `translate(TABLE.key)`. The marker is how the
 * coverage test finds the string.
 */
export function msg(text: string): string {
  return text;
}

/**
 * A table of marked messages whose values are translated when they are read, so `TABLE.key` follows the
 * current language even though the table itself is built once when the module loads.
 */
export function lazyMessages<T extends Record<string, string | null>>(table: T): T {
  const out = {} as T;
  for (const key of Object.keys(table) as (keyof T)[]) {
    Object.defineProperty(out, key, {
      enumerable: true,
      get: () => {
        const value = table[key];
        return (typeof value === "string" ? translate(value) : value) as T[keyof T];
      },
    });
  }
  return out;
}
