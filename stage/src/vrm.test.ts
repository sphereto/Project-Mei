import { readFileSync } from "node:fs";
import { describe, expect, it, vi } from "vitest";
import * as THREE from "three";
import { VrmCharacter } from "./vrm";
import { STILL } from "./idle";
import { sampleVrma } from "./vrma-fixture";
import { NEUTRAL, type Emote } from "./reactions";

/** The new inputs, switched off: on her feet, awake, no reaction. */
const CALM = { floorSit: 0, slump: 0, emote: NEUTRAL, idle: STILL, clips: [] };

// test-fixtures/test-model.vrm is a tiny original VRM 1.0 file written by make_test_vrm.py.
function loadFixture(): ArrayBuffer {
  const file = readFileSync(new URL("../test-fixtures/test-model.vrm", import.meta.url));
  return file.buffer.slice(file.byteOffset, file.byteOffset + file.byteLength) as ArrayBuffer;
}

describe("VrmCharacter", () => {
  it("loads a VRM 1.0 file and reports its name", async () => {
    const character = await VrmCharacter.fromBuffer(loadFixture());
    expect(character.label).toContain("Synthetic test model");
  });

  it("rejects bytes that are not a model", async () => {
    await expect(VrmCharacter.fromBuffer(new ArrayBuffer(16))).rejects.toThrow();
  });

  it("scales to the standard height and produces body segments with sane sizes", async () => {
    const character = await VrmCharacter.fromBuffer(loadFixture());
    const segments = character.segments();
    expect(segments.length).toBeGreaterThanOrEqual(10);
    for (const s of segments) {
      expect(Number.isFinite(s.a.x + s.a.y + s.a.z + s.b.x + s.b.y + s.b.z)).toBe(true);
      expect(s.radius).toBeGreaterThan(0);
    }
  });

  it("finds a head position and survives an update with gaze, blink and breath", async () => {
    const character = await VrmCharacter.fromBuffer(loadFixture());
    const head = character.headPosition(new THREE.Vector3());
    expect(head.y).toBeGreaterThan(0);
    character.update({
      dt: 1 / 60,
      time: 1,
      gaze: { yaw: 0.4, pitch: -0.2 },
      blink: 1, mouth: 0,
      breath: 0.5,
      lookTarget: new THREE.Vector3(1, 1, 3),
      walk: { blend: 0, phase: 0 },
      sit: 0,
      ...CALM,
    });
    expect(Number.isFinite(character.headPosition(new THREE.Vector3()).x)).toBe(true);
  });
});

describe("VrmCharacter physics and pose", () => {
  const frame = (character: VrmCharacter, seconds: number) => {
    for (let t = 0; t < seconds; t += 1 / 60) {
      character.update({
        dt: 1 / 60,
        time: t,
        gaze: { yaw: 0, pitch: 0 },
        blink: 0, mouth: 0,
        breath: 0,
        lookTarget: new THREE.Vector3(0, 1, 3),
      walk: { blend: 0, phase: 0 },
      sit: 0,
      ...CALM,
      });
    }
  };

  const hairTip = (character: VrmCharacter) =>
    (character.root.getObjectByName("hair3") as THREE.Object3D).getWorldPosition(new THREE.Vector3());

  /** Loads, runs a moment at the origin, then moves her to where the stage puts her (far from the origin). */
  async function movedCharacter(resetAfterMove: boolean, secondsAfterMove: number) {
    const character = await VrmCharacter.fromBuffer(loadFixture());
    frame(character, 0.5);
    character.root.position.set(8.5, 0.24, 0);
    character.root.updateMatrixWorld(true);
    if (resetAfterMove) character.resetPhysics();
    frame(character, secondsAfterMove);
    return character;
  }

  /** How far sideways the hair tip is from her head. Hanging hair is near 0; hair flung toward the old place is far. */
  const sidewaysOffset = (character: VrmCharacter) =>
    Math.abs(hairTip(character).x - character.headPosition(new THREE.Vector3()).x);

  it("hair hangs normally right after she is moved, once physics is reset", async () => {
    const character = await movedCharacter(true, 1 / 60);
    expect(sidewaysOffset(character)).toBeLessThan(0.3);
  });

  it("without the reset the hair is flung toward its old position (the bug this guards against)", async () => {
    const character = await movedCharacter(false, 1 / 60);
    expect(sidewaysOffset(character)).toBeGreaterThan(0.5);
  });

  it("settles instead of oscillating forever, and survives a very long frame", async () => {
    const character = await movedCharacter(true, 1 / 60);
    frame(character, 4);
    const before = hairTip(character).clone();
    frame(character, 1);
    expect(hairTip(character).distanceTo(before)).toBeLessThan(0.02);
    character.update({
      dt: 5,
      time: 99,
      gaze: { yaw: 0, pitch: 0 },
      blink: 0, mouth: 0,
      breath: 0,
      lookTarget: new THREE.Vector3(0, 1, 3),
      walk: { blend: 0, phase: 0 },
      sit: 0,
      ...CALM,
    });
    expect(sidewaysOffset(character)).toBeLessThan(0.3);
  });

  it("lowers the arms from the T-pose", async () => {
    const character = await VrmCharacter.fromBuffer(loadFixture());
    frame(character, 0.2);
    const arm = character.segments().find((s) => Math.abs(s.a.x - s.b.x) < Math.abs(s.a.y - s.b.y) && s.a.y > 0.8 && Math.abs(s.a.x) > 0.1);
    expect(arm, "an arm segment pointing mostly downward").toBeDefined();
    expect((arm as { a: THREE.Vector3; b: THREE.Vector3 }).b.y).toBeLessThan((arm as { a: THREE.Vector3 }).a.y);
  });
});

describe("VrmCharacter walking", () => {
  const input = (blend: number, phase: number) => ({
    dt: 1 / 60,
    time: 0,
    gaze: { yaw: 0, pitch: 0 },
    blink: 0, mouth: 0,
    breath: 0,
    lookTarget: new THREE.Vector3(0, 1, 3),
    walk: { blend, phase },
    sit: 0,
    ...CALM,
  });

  it("swings the legs in opposition while walking and keeps them still when standing", async () => {
    const character = await VrmCharacter.fromBuffer(loadFixture());
    const leg = (name: "leftUpperLeg" | "rightUpperLeg") =>
      (character as unknown as { vrm: { humanoid: { getNormalizedBoneNode(n: string): THREE.Object3D } } }).vrm.humanoid.getNormalizedBoneNode(name);
    character.update(input(0, 1));
    expect(leg("leftUpperLeg").rotation.x).toBeCloseTo(0, 9);
    character.update(input(1, Math.PI / 2));
    expect(leg("leftUpperLeg").rotation.x).toBeLessThan(-0.3);
    expect(leg("rightUpperLeg").rotation.x).toBeGreaterThan(0.3);
  });
});


describe("VrmCharacter resting and reacting", () => {
  const input = (extra: Partial<{ floorSit: number; slump: number; emote: Emote }>) => ({
    dt: 1 / 60,
    time: 0,
    gaze: { yaw: 0, pitch: 0 },
    blink: 0, mouth: 0,
    breath: 0,
    lookTarget: new THREE.Vector3(0, 1, 3),
    walk: { blend: 0, phase: 0 },
    sit: 0,
    ...CALM,
    ...extra,
  });
  const bone = (character: VrmCharacter, name: string) =>
    (character as unknown as { vrm: { humanoid: { getNormalizedBoneNode(n: string): THREE.Object3D } } }).vrm.humanoid.getNormalizedBoneNode(name);

  it("sits on the floor with her legs out in front", async () => {
    const character = await VrmCharacter.fromBuffer(loadFixture());
    character.update(input({ floorSit: 1 }));
    expect(bone(character, "leftUpperLeg").rotation.x).toBeLessThan(-1);
    expect(bone(character, "rightUpperLeg").rotation.x).toBeLessThan(-1);
  });

  it("folds forward when asleep", async () => {
    const character = await VrmCharacter.fromBuffer(loadFixture());
    character.update(input({ floorSit: 1, slump: 1 }));
    expect(bone(character, "head").rotation.x).toBeGreaterThan(0.4);
    expect(bone(character, "spine").rotation.x).toBeGreaterThan(0.2);
  });

  it("shows the reaction's expression and clears the others, even on a model that lacks them", async () => {
    const character = await VrmCharacter.fromBuffer(loadFixture());
    const manager = (character as unknown as { vrm: { expressionManager: { setValue(n: string, v: number): void } } }).vrm.expressionManager;
    const set = new Map<string, number>();
    const original = manager.setValue.bind(manager);
    manager.setValue = (name, value) => {
      set.set(name, value);
      original(name, value);
    };
    character.update(input({ emote: { expression: "happy", weight: 0.8, headYaw: 0, headPitch: 0, bob: 0, wave: 0, swing: 0 } }));
    expect(set.get("happy")).toBeCloseTo(0.8, 5);
    expect(set.get("angry")).toBe(0);
    expect(set.get("surprised")).toBe(0);
    character.update(input({}));
    expect(set.get("happy")).toBe(0);
  });

  it("turns her head with the reaction", async () => {
    const character = await VrmCharacter.fromBuffer(loadFixture());
    character.update(input({ emote: { expression: "angry", weight: 1, headYaw: 0.3, headPitch: 0, bob: 0, wave: 0, swing: 0 } }));
    expect(bone(character, "head").rotation.y).toBeGreaterThan(0.1);
  });
});

describe("the model she ships with (VRM 0.x)", () => {
  it("stands with her arms down, not up", async () => {
    // It has textures, which the loader decodes through browser globals. Node has none; the pose does not need them.
    vi.stubGlobal("self", globalThis);
    const quiet = vi.spyOn(console, "error").mockImplementation(() => {});
    const file = readFileSync(new URL("../../../characters/default-maid/model.vrm", import.meta.url));
    const bytes = file.buffer.slice(file.byteOffset, file.byteOffset + file.byteLength) as ArrayBuffer;
    const character = await VrmCharacter.fromBuffer(bytes);
    character.update({
      dt: 1 / 60,
      time: 0,
      gaze: { yaw: 0, pitch: 0 },
      blink: 0, mouth: 0,
      breath: 0,
      lookTarget: new THREE.Vector3(0, 1, 3),
      walk: { blend: 0, phase: 0 },
      sit: 0,
      ...CALM,
    });
    // Arm segments run downward: each starts higher than it ends.
    const arms = character.segments().filter((s) => Math.abs(s.a.x) > 0.05 && s.a.y > 0.8 && s.radius < 0.08);
    expect(arms.length).toBeGreaterThanOrEqual(4);
    for (const arm of arms) expect(arm.b.y).toBeLessThan(arm.a.y);

    // Its surprised face is a custom one with a capital letter; a startled reaction has to reach it.
    const manager = (character as unknown as { vrm: { expressionManager: { getValue(n: string): number | null } } }).vrm
      .expressionManager;
    character.update({
      dt: 1 / 60,
      time: 0,
      gaze: { yaw: 0, pitch: 0 },
      blink: 0, mouth: 0,
      breath: 0,
      lookTarget: new THREE.Vector3(0, 1, 3),
      walk: { blend: 0, phase: 0 },
      sit: 0,
      ...CALM,
      emote: { ...NEUTRAL, expression: "surprised", weight: 0.7 },
    });
    expect(manager.getValue("Surprised")).toBeCloseTo(0.7, 5);
    quiet.mockRestore();
    vi.unstubAllGlobals();
  });
});

describe("VrmCharacter clips", () => {
  const still = (character: VrmCharacter, weight: number) =>
    character.update({
      dt: 1 / 60,
      time: 0,
      gaze: { yaw: 0, pitch: 0 },
      blink: 0, mouth: 0,
      breath: 0,
      lookTarget: new THREE.Vector3(0, 1, 3),
      walk: { blend: 0, phase: 0 },
      sit: 0,
      ...CALM,
      clips: weight > 0 ? [{ slot: "idle.stand", time: 0.5, weight }] : [],
    });
  const shipped = () => {
    vi.stubGlobal("self", globalThis); // the texture loader looks for it
    const file = readFileSync(new URL("../../../characters/default-maid/model.vrm", import.meta.url));
    return file.buffer.slice(file.byteOffset, file.byteOffset + file.byteLength) as ArrayBuffer;
  };
  const handHeight = (character: VrmCharacter) => {
    character.root.updateMatrixWorld(true);
    // The end of the left arm chain in the hit-map segments is the highest or lowest thing on her left side.
    const left = character.segments().flatMap((s) => [s.a, s.b]).filter((p) => p.x > 0.15);
    return Math.max(...left.map((p) => p.y));
  };

  for (const [what, load] of [
    ["a 1.0 model", loadFixture],
    ["the built-in 0.x model", shipped],
  ] as const) {
    it(`lays a clip over ${what}, and lets go of it`, async () => {
      const character = await VrmCharacter.fromBuffer(load());
      expect(character.clipSeconds("idle.stand")).toBeNull();
      await character.addClip("idle.stand", sampleVrma());
      expect(character.clipSeconds("idle.stand")).toBeCloseTo(1);
      still(character, 0);
      const down = handHeight(character);
      still(character, 1);
      expect(handHeight(character)).toBeGreaterThan(down + 0.3);
      still(character, 0);
      expect(handHeight(character)).toBeCloseTo(down, 2);
    }, 30_000);
  }

  it("refuses a file that is not a clip", async () => {
    const character = await VrmCharacter.fromBuffer(loadFixture());
    await expect(character.addClip("idle.stand", loadFixture())).rejects.toThrow();
  });
});
