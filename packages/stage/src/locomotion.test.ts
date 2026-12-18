import { describe, expect, it } from "vitest";
import { BodyClock, floorFor, poseAt, walkPhase, type BodyView, type Directive } from "./locomotion";

const walk: Directive = { type: "goTo", fromX: 100, toX: 500, speedPxPerS: 50, startMs: 1000 };

describe("poseAt", () => {
  it("stands where it is told", () => {
    expect(poseAt({ type: "stand", x: 321 }, 99999)).toEqual({ x: 321, walking: false, direction: 0 });
  });

  it("walks right at the given speed", () => {
    expect(poseAt(walk, 1000)).toEqual({ x: 100, walking: true, direction: 1 });
    expect(poseAt(walk, 3000)).toEqual({ x: 200, walking: true, direction: 1 });
  });

  it("walks left", () => {
    const left: Directive = { type: "goTo", fromX: 500, toX: 100, speedPxPerS: 50, startMs: 0 };
    expect(poseAt(left, 2000)).toEqual({ x: 400, walking: true, direction: -1 });
  });

  it("stops at the destination and stays there", () => {
    expect(poseAt(walk, 1000 + 8000)).toEqual({ x: 500, walking: false, direction: 0 });
    expect(poseAt(walk, 1_000_000)).toEqual({ x: 500, walking: false, direction: 0 });
  });

  it("does not move backwards before the start time", () => {
    expect(poseAt(walk, 0).x).toBe(100);
  });

  it("treats a zero-length walk as standing", () => {
    expect(poseAt({ type: "goTo", fromX: 5, toX: 5, speedPxPerS: 10, startMs: 0 }, 0).walking).toBe(false);
  });
});

describe("BodyClock", () => {
  const view = (nowMs: number, directive: Directive): BodyView => ({
    nowMs,
    activity: "x",
    floor: { minX: 0, maxX: 1000 },
    directive,
  });

  it("is not attached until a view arrives", () => {
    const clock = new BodyClock();
    expect(clock.attached).toBe(false);
    expect(clock.pose(0)).toBeNull();
  });

  it("joins a walk part-way through", () => {
    const clock = new BodyClock();
    // Engine time 3000 when the local clock reads 500: the walk started 2 s ago, so she is 100 px along.
    clock.attach(view(3000, walk), 500);
    expect(clock.pose(500)?.x).toBe(200);
    // One second later (local) she has gone 50 px further.
    expect(clock.pose(1500)?.x).toBe(250);
  });

  it("applies newer events and ignores ones older than what it knows", () => {
    const clock = new BodyClock();
    clock.attach(view(5000, { type: "stand", x: 10 }), 0);
    clock.apply({ atMs: 4000, activity: "old", directive: { type: "stand", x: 999 } });
    expect(clock.pose(0)?.x).toBe(10);
    clock.apply({ atMs: 6000, activity: "new", directive: { type: "stand", x: 77 } });
    expect(clock.pose(0)?.x).toBe(77);
    clock.apply({ atMs: 5500, activity: "late", directive: { type: "stand", x: 1 } });
    expect(clock.pose(0)?.x).toBe(77);
  });

  it("ignores events before attaching", () => {
    const clock = new BodyClock();
    clock.apply({ atMs: 1, activity: "a", directive: { type: "stand", x: 1 } });
    expect(clock.attached).toBe(false);
  });
});

describe("floorFor and walkPhase", () => {
  it("leaves margins on both sides", () => {
    expect(floorFor(1920, 140, 170)).toEqual({ minX: 140, maxX: 1750 });
  });

  it("never returns an inverted floor on a tiny window", () => {
    const floor = floorFor(100, 140, 170);
    expect(floor.maxX).toBeGreaterThanOrEqual(floor.minX);
  });

  it("makes one cycle per stride length", () => {
    expect(walkPhase(0)).toBe(0);
    expect(walkPhase(1.1)).toBeCloseTo(Math.PI * 2, 9);
  });
});
