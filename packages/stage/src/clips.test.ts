import { describe, expect, it } from "vitest";
import { ClipBlender, FADE_S, wantedClip, type Doing } from "./clips";

const standing: Doing = { held: false, perched: false, otherPose: false, react: null, gesture: null };
const all = () => true;

describe("wantedClip", () => {
  it("picks by what she is doing, the most pressing first", () => {
    expect(wantedClip(standing, all)?.slot).toBe("idle.stand");
    expect(wantedClip({ ...standing, gesture: { slot: "idle.stretch", time: 1 } }, all)).toEqual({ slot: "idle.stretch", time: 1 });
    expect(wantedClip({ ...standing, react: { kind: "huff", elapsedMs: 500 } }, all)).toEqual({ slot: "reaction.poke", time: 0.5 });
    expect(wantedClip({ ...standing, react: { kind: "happy", elapsedMs: 0 } }, all)?.slot).toBe("reaction.pat");
    expect(wantedClip({ ...standing, perched: true }, all)?.slot).toBe("sit.edge");
    expect(wantedClip({ ...standing, perched: true, held: true }, all)?.slot).toBe("held.dangle");
  });

  it("leaves the code movement showing when there is no clip for what she is doing", () => {
    const onlyStand = (slot: string) => slot === "idle.stand";
    expect(wantedClip({ ...standing, gesture: { slot: "idle.stretch", time: 1 } }, onlyStand)).toBeNull();
    expect(wantedClip({ ...standing, react: { kind: "talk", elapsedMs: 0 } }, all)).toBeNull();
    expect(wantedClip({ ...standing, otherPose: true }, all)).toBeNull();
  });
});

describe("ClipBlender", () => {
  it("fades a clip in, and crosses over to the next", () => {
    const blender = new ClipBlender();
    const half = blender.update(FADE_S / 2, { slot: "idle.stand", time: 0 });
    expect(half).toEqual([{ slot: "idle.stand", time: FADE_S / 2, weight: 0.5 }]);
    blender.update(1, { slot: "idle.stand", time: 0 });
    const crossing = blender.update(FADE_S / 2, { slot: "reaction.poke", time: 0.1 });
    expect(crossing.map((l) => [l.slot, l.weight])).toEqual([
      ["idle.stand", 0.5],
      ["reaction.poke", 0.5],
    ]);
    expect(crossing[1]!.time).toBe(0.1); // a play-once clip follows the given time
    expect(blender.update(1, { slot: "reaction.poke", time: 2 })).toEqual([{ slot: "reaction.poke", time: 2, weight: 1 }]);
    expect(blender.update(1, null)).toEqual([]);
  });
});
