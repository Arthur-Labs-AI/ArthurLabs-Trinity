import { describe, expect, it } from "vitest";
import { analysisUsd } from "./ConnectionEvidence";

describe("analysis cost display", () => {
  it("never shows a real spend as USD 0.00", () => {
    // A first project analysis cost about 3,100 micro-USD and used to read "USD 0.00".
    expect(analysisUsd(3_100)).toBe("USD 0.0031");
    expect(analysisUsd(100)).toBe("USD 0.0001");
    expect(analysisUsd(99)).toBe("< USD 0.0001");
    expect(analysisUsd(1)).toBe("< USD 0.0001");
  });

  it("keeps cents from one cent upwards, and USD 0.00 only for nothing", () => {
    expect(analysisUsd(0)).toBe("USD 0.00");
    expect(analysisUsd(10_000)).toBe("USD 0.01");
    expect(analysisUsd(76_058)).toBe("USD 0.08");
    expect(analysisUsd(4_728_468)).toBe("USD 4.73");
  });
});
