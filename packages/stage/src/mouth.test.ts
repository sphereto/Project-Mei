import { describe, expect, it } from "vitest";
import { Mouth } from "./mouth";

describe("Mouth", () => {
  it("follows the levels, then shuts", () => {
    const mouth = new Mouth();
    mouth.start(40, [100, 0], 1000);
    expect(mouth.open(1000)).toBeCloseTo(0.7);
    expect(mouth.open(1020)).toBeCloseTo(0.35);
    expect(mouth.open(1080)).toBe(0);
    expect(mouth.speaking(1080)).toBe(false);
  });

  it("shuts when stopped", () => {
    const mouth = new Mouth();
    mouth.start(40, [100], 0);
    mouth.start(40, [], 10);
    expect(mouth.open(10)).toBe(0);
  });
});
