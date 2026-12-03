import { afterEach, describe, expect, test } from "vitest";
import { getLanguage, setLanguage, translate } from "./index";
import { bg } from "./bg";

const SOURCES = import.meta.glob<string>("../**/*.{ts,tsx}", { query: "?raw", import: "default", eager: true });

/** Every `t("…")` / `translate("…")` call written with a plain double-quoted literal. */
function usedKeys(): Map<string, string> {
  const keys = new Map<string, string>();
  const call = /\b(?:t|translate|msg)\(\s*("(?:[^"\\\n]|\\.)*")/g;
  for (const [file, text] of Object.entries(SOURCES)) {
    if (/\.test\.tsx?$|\/i18n\/|\/test\//.test(file) || file.startsWith("./")) continue;
    for (const match of text.matchAll(call)) keys.set(JSON.parse(match[1] as string) as string, file);
  }
  return keys;
}

describe("Bulgarian translation", () => {
  afterEach(() => setLanguage("en"));

  test("every string passed to t() has a Bulgarian translation", () => {
    const missing = [...usedKeys()].filter(([key]) => bg[key] === undefined).map(([key, file]) => `${file}: ${key}`);
    expect(missing).toEqual([]);
  });

  test("no translation is left empty or identical placeholder-free of its variables", () => {
    for (const [key, value] of Object.entries(bg)) {
      expect(value.trim(), key).not.toBe("");
      const placeholders = (text: string) => [...text.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();
      expect(placeholders(value), key).toEqual(placeholders(key));
    }
  });

  test("falls back to English for an unknown string and fills placeholders", () => {
    setLanguage("bg");
    expect(translate("A string nobody translated")).toBe("A string nobody translated");
    expect(translate("Hello {name}", { name: "Ana" })).toBe("Hello Ana");
  });

  test("setLanguage switches, remembers the choice and sets <html lang>", () => {
    setLanguage("bg");
    expect(getLanguage()).toBe("bg");
    expect(window.localStorage.getItem("arthur.language")).toBe("bg");
    expect(document.documentElement.lang).toBe("bg");
    expect(translate("Settings")).toBe("Настройки");
  });
});
