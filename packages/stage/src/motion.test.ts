import { describe, expect, it } from "vitest";
import { BlinkScheduler, Smoothed, breathing, gazeToward, DEFAULT_GAZE_LIMITS } from "./motion";

describe("gazeToward", () => {
  const head = { x: 500, y: 400 };

  it("looks straight ahead with no cursor", () => {
    expect(gazeToward(head, null)).toEqual({ yaw: 0, pitch: 0 });
  });

  it("turns right for a cursor to the right and left for the left", () => {
    expect(gazeToward(head, { x: 700, y: 400 }).yaw).toBeGreaterThan(0);
    expect(gazeToward(head, { x: 300, y: 400 }).yaw).toBeLessThan(0);
  });

  it("looks down for a cursor below and up for one above (y grows downward)", () => {
    expect(gazeToward(head, { x: 500, y: 600 }).pitch).toBeGreaterThan(0);
    expect(gazeToward(head, { x: 500, y: 200 }).pitch).toBeLessThan(0);
  });

  it("is symmetric", () => {
    const right = gazeToward(head, { x: 700, y: 400 }).yaw;
    const left = gazeToward(head, { x: 300, y: 400 }).yaw;
    expect(right).toBeCloseTo(-left, 12);
  });

  it("clamps to the limits however far the cursor is", () => {
    const far = gazeToward(head, { x: 1e6, y: -1e6 });
    expect(far.yaw).toBeCloseTo(DEFAULT_GAZE_LIMITS.maxYaw, 12);
    expect(far.pitch).toBeCloseTo(-DEFAULT_GAZE_LIMITS.maxPitch, 12);
  });
});

describe("Smoothed", () => {
  it("converges to the target without overshooting", () => {
    const s = new Smoothed(0);
    let max = 0;
    for (let i = 0; i < 300; i++) max = Math.max(max, s.step(1, 1 / 60, 12));
    expect(max).toBeLessThanOrEqual(1 + 1e-9);
    expect(s.value).toBeCloseTo(1, 4);
  });

  it("gives the same result whether frames are fast or slow", () => {
    const fast = new Smoothed(0);
    for (let i = 0; i < 60; i++) fast.step(1, 1 / 60, 10);
    const slow = new Smoothed(0);
    for (let i = 0; i < 4; i++) slow.step(1, 0.25, 10);
    expect(fast.value).toBeCloseTo(slow.value, 6);
  });

  it("stays finite for a huge time step", () => {
    const s = new Smoothed(0);
    expect(s.step(1, 1e6, 10)).toBeCloseTo(1, 9);
  });
});

describe("BlinkScheduler", () => {
  const run = (rng: () => number, seconds: number, dt = 1 / 60) => {
    const blink = new BlinkScheduler(rng);
    const samples: number[] = [];
    for (let t = 0; t < seconds; t += dt) samples.push(blink.update(dt));
    return samples;
  };

  it("stays within 0..1", () => {
    const samples = run(() => 0.3, 60);
    expect(Math.min(...samples)).toBeGreaterThanOrEqual(0);
    expect(Math.max(...samples)).toBeLessThanOrEqual(1);
  });

  it("starts open, blinks fully, then waits again", () => {
    // rng 0.5 gives a 5 s wait and no double blink (0.5 > 1/6).
    const samples = run(() => 0.5, 7);
    expect(samples[0]).toBe(0);
    expect(Math.max(...samples)).toBe(1);
    expect(samples[samples.length - 1]).toBe(0);
    const closedFrames = samples.filter((v) => v > 0).length;
    expect(closedFrames).toBeGreaterThan(5); // roughly 0.23 s at 60 fps
    expect(closedFrames).toBeLessThan(25);
  });

  it("blinks about every few seconds, not constantly", () => {
    let seed = 7;
    const rng = () => ((seed = (seed * 16807) % 2147483647) / 2147483647);
    const samples = run(rng, 120);
    let blinks = 0;
    for (let i = 1; i < samples.length; i++) {
      if ((samples[i - 1] as number) === 0 && (samples[i] as number) > 0) blinks++;
    }
    expect(blinks).toBeGreaterThan(15); // at most one per 6 s
    expect(blinks).toBeLessThan(80); // at least one per 2 s (doubles count twice)
  });

  it("stays finite and in range when frames are very long", () => {
    const blink = new BlinkScheduler(() => 0.5);
    for (let i = 0; i < 20; i++) {
      const v = blink.update(1);
      expect(v).toBeGreaterThanOrEqual(0);
      expect(v).toBeLessThanOrEqual(1);
    }
  });

  it("can double blink", () => {
    const samples = run(() => 0.1, 4); // 0.1 < 1/6 so every blink is a double
    let rises = 0;
    for (let i = 1; i < samples.length; i++) {
      if ((samples[i - 1] as number) < 0.05 && (samples[i] as number) >= 0.05) rises++;
    }
    expect(rises).toBeGreaterThanOrEqual(2);
  });
});

describe("breathing", () => {
  it("cycles between 0 and 1 every 4 seconds", () => {
    expect(breathing(0)).toBeCloseTo(0, 12);
    expect(breathing(2)).toBeCloseTo(1, 12);
    expect(breathing(4)).toBeCloseTo(0, 12);
  });
});
