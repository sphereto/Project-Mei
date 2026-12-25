import { describe, expect, it } from "vitest";
import { stance, weightSide } from "./stance";

describe("stance", () => {
  it("rests on one leg, then the other, without jumping", () => {
    expect(weightSide(10)).toBe(1);
    expect(weightSide(34)).toBe(-1);
    for (let t = 0; t < 100; t += 0.05) {
      expect(Math.abs(weightSide(t + 0.05) - weightSide(t))).toBeLessThan(0.1);
    }
  });

  it("tilts the shoulders against the hips and bends only the free knee", () => {
    const s = stance(10, 1);
    expect(s.hipRoll).toBeGreaterThan(0);
    expect(s.hipRoll + s.spineRoll).toBeLessThan(0);
    expect(s.bend).toEqual({ left: 0, right: 0.17 });
  });

  it("does nothing unless she is standing", () => {
    expect(stance(10, 0).hipRoll).toBe(0);
  });
});
