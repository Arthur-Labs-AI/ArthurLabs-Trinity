import { afterEach, describe, expect, it } from "vitest";
import { setLanguage, translate } from "../i18n";
import { dayLabel, formatMoment } from "./format";

const NOW = new Date(2026, 11, 20, 12, 0);
const OLD = new Date(2026, 11, 1, 20, 6).toISOString();

describe("dates and lineage words follow the interface language", () => {
  afterEach(() => setLanguage("en"));

  it("writes dates in Bulgarian when Bulgarian is chosen, whatever the system locale is", () => {
    setLanguage("bg");
    expect(formatMoment(OLD)).toMatch(/^вт, 1\.12/);
    expect(dayLabel(OLD, NOW)).toMatch(/^вт, 1\.12/);
  });

  it("has Bulgarian words for the revision summary and rail", () => {
    setLanguage("bg");
    for (const word of ["branch", "branches", "merge", "merges", "current"]) expect(translate(word)).toMatch(/^[а-я]+$/);
  });
});
