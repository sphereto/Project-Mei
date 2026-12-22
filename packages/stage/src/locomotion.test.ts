import { describe, expect, it } from "vitest";
import { BodyClock, edgeInsets, floorFor, poseAt, walkPhase, type BodyView, type Directive } from "./locomotion";

const walk: Directive = { type: "goTo", fromX: 100, toX: 500, speedPxPerS: 50, startMs: 1000 };

describe("poseAt", () => {
  it("stands where it is told", () => {
    expect(poseAt({ type: "stand", x: 321 }, 99999)).toMatchObject({ x: 321, walking: false, direction: 0, mode: "free" });
  });

  it("walks right at the given speed", () => {
    expect(poseAt(walk, 1000)).toMatchObject({ x: 100, walking: true, direction: 1 });
    expect(poseAt(walk, 3000)).toMatchObject({ x: 200, walking: true, direction: 1 });
  });

  it("walks left", () => {
    const left: Directive = { type: "goTo", fromX: 500, toX: 100, speedPxPerS: 50, startMs: 0 };
    expect(poseAt(left, 2000)).toMatchObject({ x: 400, walking: true, direction: -1 });
  });

  it("stops at the destination and stays there", () => {
    expect(poseAt(walk, 1000 + 8000)).toMatchObject({ x: 500, walking: false, direction: 0 });
    expect(poseAt(walk, 1_000_000)).toMatchObject({ x: 500, walking: false, direction: 0 });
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
    floor: { minX: 0, maxX: 1000, hideInset: 0, peekInset: 0 },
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
    expect(floorFor(1920, 140, 170)).toMatchObject({ minX: 140, maxX: 1750 });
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

describe("being handled", () => {
  it("holds her where she was picked up", () => {
    expect(poseAt({ type: "held", x: 640 }, 5)).toMatchObject({ x: 640, y: 0, mode: "held", walking: false });
  });

  it("falls with gravity and then is free on the floor", () => {
    const fall: Directive = { type: "fall", x: 300, fromY: 400, toY: 0, gravityPxPerS2: 2500, startMs: 1000 };
    expect(poseAt(fall, 1000)).toMatchObject({ x: 300, y: 400, mode: "falling" });
    // After 0.4 s she has dropped 0.5 * 2500 * 0.16 = 200 px.
    expect(poseAt(fall, 1400).y).toBeCloseTo(200, 6);
    expect(poseAt(fall, 5000)).toMatchObject({ y: 0, mode: "free" });
  });

  it("hides turned toward the screen and slides out when peeking", () => {
    const left: Directive = { type: "hide", side: "left", hiddenX: -35, peekX: 30, peeking: false };
    expect(poseAt(left, 0)).toMatchObject({ x: -35, mode: "hidden", direction: 1, peeking: false });
    expect(poseAt({ ...left, peeking: true } as Directive, 0)).toMatchObject({ x: 30, peeking: true });
    const right: Directive = { type: "hide", side: "right", hiddenX: 1635, peekX: 1570, peeking: false };
    expect(poseAt(right, 0)).toMatchObject({ x: 1635, direction: -1 });
  });

  it("works out insets so a sliver or a peek stays on screen", () => {
    // 170 px margin, 60 px half body: hidden centre at 25 - 60 = -35 px, so 205 px beyond the floor's end.
    expect(edgeInsets(170, 60, 25, 90)).toEqual({ hideInset: 205, peekInset: 140 });
  });
});

describe("windows", () => {
  it("lands a fall on a window edge instead of the floor", () => {
    const fall: Directive = { type: "fall", x: 300, fromY: 700, toY: 450, gravityPxPerS2: 2500, startMs: 0 };
    expect(poseAt(fall, 0)).toMatchObject({ y: 700, mode: "falling" });
    expect(poseAt(fall, 10_000)).toMatchObject({ y: 450, mode: "free" });
  });

  it("sits on a window", () => {
    const sit: Directive = { type: "perch", windowId: 7, relX: 300, x: 600, y: 450 };
    expect(poseAt(sit, 0)).toMatchObject({ x: 600, y: 450, mode: "perched", perch: { windowId: 7, relX: 300 } });
  });
});

describe("staying where she is left", () => {
  const float = { type: "float", fromX: 400, x: 400, y: 300, startMs: 1000 } as const;

  it("dips a little after being let go and comes back to exactly that spot", () => {
    expect(poseAt(float, 1000).y).toBe(300);
    expect(poseAt(float, 1120).y).toBeLessThan(285);
    expect(poseAt(float, 1370).y).toBeGreaterThan(300);
    expect(poseAt(float, 5000)).toMatchObject({ x: 400, y: 300, mode: "free", walking: false });
  });

  it("does not sink below the floor, and glides when coming out of hiding", () => {
    expect(poseAt({ ...float, y: 0 }, 1120).y).toBe(0);
    const out = { ...float, fromX: -100, x: 200 };
    expect(poseAt(out, 1000).x).toBe(-100);
    expect(poseAt(out, 1250).x).toBeCloseTo(50);
    expect(poseAt(out, 2000).x).toBe(200);
  });

  it("keeps her height while reacting or hiding", () => {
    expect(poseAt({ type: "react", x: 1, y: 250, kind: "pat", startMs: 0, durationMs: 100 }, 10).y).toBe(250);
    const hide = { type: "hide", side: "left", hiddenX: -1, peekX: 1, peeking: false, y: 120 } as const;
    expect(poseAt(hide, 0).y).toBe(120);
  });
});
