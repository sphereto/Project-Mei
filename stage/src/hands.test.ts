import { describe, expect, it } from "vitest";
import { handPose } from "./hands";

const bend = (side: "left" | "right", bone: string, relaxed = 1) =>
  Math.abs(handPose(side, relaxed, 0).find((b) => b.bone === `${side}${bone}`)!.z);

describe("handPose", () => {
  it("curls more toward the little finger", () => {
    const knuckles = ["Index", "Middle", "Ring", "Little"].map((f) => bend("left", `${f}Proximal`));
    expect(knuckles).toEqual([...knuckles].sort((a, b) => a - b));
  });

  it("fans index and little finger apart, mirrored between the hands", () => {
    const fan = (side: "left" | "right", f: string) =>
      handPose(side, 1, 0).find((b) => b.bone === `${side}${f}Proximal`)!.y;
    expect(Math.sign(fan("left", "Index"))).toBe(-Math.sign(fan("left", "Little")));
    expect(fan("right", "Index")).toBeCloseTo(-fan("left", "Index"));
  });

  it("opens flat for a wave", () => {
    expect(bend("right", "LittleProximal", 0)).toBe(0);
  });
});
