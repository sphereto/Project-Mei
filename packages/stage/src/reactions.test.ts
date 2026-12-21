import { describe, expect, it } from "vitest";
import { KNOWN_KINDS, NEUTRAL, emoteFor, envelope } from "./reactions";
import { PatDetector } from "./pat";
import { poseAt } from "./locomotion";
import { readFileSync } from "node:fs";

interface ReactionDef {
  kind: string;
}
const profile = JSON.parse(
  readFileSync(new URL("../../../characters/default-maid/profile/activities.json", import.meta.url), "utf8"),
) as { reactions: { poke: ReactionDef[]; pat: ReactionDef; wake: ReactionDef; landing: ReactionDef[]; talk: ReactionDef } };

describe("envelope", () => {
  it("is zero outside the reaction and one in the middle", () => {
    expect(envelope(-1, 2, 0.2, 0.4)).toBe(0);
    expect(envelope(0, 2, 0.2, 0.4)).toBe(0);
    expect(envelope(1, 2, 0.2, 0.4)).toBe(1);
    expect(envelope(2, 2, 0.2, 0.4)).toBe(0);
    expect(envelope(5, 2, 0.2, 0.4)).toBe(0);
  });

  it("eases in and out", () => {
    const early = envelope(0.1, 2, 0.2, 0.4);
    expect(early).toBeGreaterThan(0);
    expect(early).toBeLessThan(1);
    expect(envelope(1.8, 2, 0.2, 0.4)).toBeLessThan(1);
  });
});

describe("emoteFor", () => {
  it("is a plain face for an unknown kind", () => {
    expect(emoteFor("whatever", 500, 2000)).toEqual(NEUTRAL);
  });

  it("starts and ends calm", () => {
    for (const kind of KNOWN_KINDS) {
      expect(emoteFor(kind, 0, 2000).weight).toBe(0);
      expect(emoteFor(kind, 2000, 2000).weight).toBe(0);
    }
  });

  it("shows the expression that fits", () => {
    expect(emoteFor("happy", 1000, 3000).expression).toBe("happy");
    expect(emoteFor("huff", 1000, 3000).expression).toBe("angry");
    expect(emoteFor("groggy", 1000, 3000).expression).toBe("relaxed");
    expect(emoteFor("happy", 1000, 3000).weight).toBeGreaterThan(0.9);
  });

  it("shakes her head when she huffs and hops when she is happy", () => {
    const yaws = [0.3, 0.4, 0.5, 0.6, 0.7].map((t) => emoteFor("huff", t * 1000, 3000).headYaw);
    expect(Math.max(...yaws)).toBeGreaterThan(0.05);
    expect(Math.min(...yaws)).toBeLessThan(-0.05);
    expect(emoteFor("happy", 1100, 3000).bob).toBeGreaterThan(0);
  });

  it("knows every kind the shipped character uses", () => {
    const r = profile.reactions;
    const kinds = [...r.poke, r.pat, r.wake, r.talk, ...r.landing].map((d) => d.kind);
    for (const kind of kinds) expect(KNOWN_KINDS).toContain(kind);
  });
});

describe("poseAt for resting and reacting", () => {
  it("settles in place", () => {
    expect(poseAt({ type: "settle", x: 400, pose: "sleep" }, 0)).toMatchObject({ x: 400, settle: "sleep", mode: "free" });
    expect(poseAt({ type: "stand", x: 400 }, 0).settle).toBeNull();
  });

  it("reports how far through a reaction she is", () => {
    const d = { type: "react", x: 300, kind: "huff", startMs: 1000, durationMs: 2000 } as const;
    expect(poseAt(d, 1500).react).toEqual({ kind: "huff", elapsedMs: 500, durationMs: 2000 });
    expect(poseAt(d, 500).react?.elapsedMs).toBe(0);
    expect(poseAt(d, 1500).x).toBe(300);
  });
});

describe("PatDetector", () => {
  /** Moves the pointer back and forth over the head, `steps` frames at 60 fps. */
  function stroke(d: PatDetector, steps: number, amplitude: number, start = 0): boolean[] {
    const out: boolean[] = [];
    for (let i = 0; i < steps; i++) {
      const x = 500 + Math.sin(i / 3) * amplitude;
      out.push(d.update(start + i * 16, { x, y: 300 }, true, true));
    }
    return out;
  }

  it("recognises rubbing back and forth", () => {
    expect(stroke(new PatDetector(), 60, 40).some(Boolean)).toBe(true);
  });

  it("does not count a pointer sweeping across her head", () => {
    const d = new PatDetector();
    let any = false;
    for (let i = 0; i < 40; i++) any ||= d.update(i * 16, { x: 400 + i * 6, y: 300 }, true, true);
    expect(any).toBe(false);
  });

  it("does not count a tiny wiggle", () => {
    expect(stroke(new PatDetector(), 60, 2).some(Boolean)).toBe(false);
  });

  it("needs the pointer to stay on her head and her to be pattable", () => {
    const off = new PatDetector();
    for (let i = 0; i < 60; i++) expect(off.update(i * 16, { x: 500 + Math.sin(i / 3) * 40, y: 300 }, false, true)).toBe(false);
    const disabled = new PatDetector();
    for (let i = 0; i < 60; i++) expect(disabled.update(i * 16, { x: 500 + Math.sin(i / 3) * 40, y: 300 }, true, false)).toBe(false);
  });

  it("waits before counting the next pat", () => {
    const d = new PatDetector();
    const first = stroke(d, 300, 40).filter(Boolean).length;
    // 300 frames is about 4.8 s: a pat every 1.5 s at most.
    expect(first).toBeGreaterThanOrEqual(2);
    expect(first).toBeLessThanOrEqual(3);
  });
});
