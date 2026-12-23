import { describe, expect, it } from "vitest";
import { IDLE_SECONDS, IdleDirector, STILL, gesturePose, type IdlePose, type IdleSlot } from "./idle";

const slots = Object.keys(IDLE_SECONDS) as IdleSlot[];
const size = (p: IdlePose) => Math.max(...Object.values(p).map(Math.abs));

/** Runs the director for `seconds`, returning the last pose. */
const run = (d: IdleDirector, seconds: number, free = true, engaged = false) => {
  let pose = STILL;
  for (let t = 0; t < seconds; t += 0.05) pose = d.update(0.05, { free, engaged });
  return pose;
};

describe("gestures", () => {
  it("start and end at rest and never jump", () => {
    for (const slot of slots) {
      const total = IDLE_SECONDS[slot];
      expect(gesturePose(slot, 0, 1)).toEqual(STILL);
      expect(gesturePose(slot, total, 1)).toEqual(STILL);
      let before = STILL;
      for (let t = 0; t <= total; t += 1 / 60) {
        const now = gesturePose(slot, t, 1);
        for (const key of Object.keys(now) as (keyof IdlePose)[]) expect(Math.abs(now[key] - before[key])).toBeLessThan(0.1);
        before = now;
      }
      expect(size(gesturePose(slot, total / 2, 1))).toBeGreaterThan(0);
    }
  });
});

describe("IdleDirector", () => {
  it("makes a gesture after a few quiet seconds, then a different one", () => {
    const d = new IdleDirector(() => 0);
    run(d, 3);
    expect(d.current).toBeNull();
    run(d, 1.5);
    const first = d.current;
    expect(first).not.toBeNull();
    run(d, IDLE_SECONDS[first!] + 8.5);
    expect(d.current).not.toBeNull();
    expect(d.current).not.toBe(first);
  });

  it("drops the gesture and goes still when she is needed for something else", () => {
    const d = new IdleDirector(() => 0);
    run(d, 5);
    const pose = run(d, 0.5, false);
    expect(d.current).toBeNull();
    expect(size(pose)).toBe(0);
  });

  it("lets a clip set a gesture's length and do its moving", () => {
    const d = new IdleDirector(() => 0);
    for (const slot of slots) d.setClipSeconds(slot, 1);
    run(d, 4.5);
    expect(d.gesture?.time).toBeLessThan(1);
    expect(run(d, 0.1).armRaise).toBe(0);
    run(d, 1.2);
    expect(d.current).toBeNull();
  });

  it("does not look around while the pointer is near", () => {
    const d = new IdleDirector(() => 0);
    for (let i = 0; i < 12; i++) {
      run(d, 6, true, true);
      expect(d.current).not.toBe("idle.look_around");
    }
  });
});
