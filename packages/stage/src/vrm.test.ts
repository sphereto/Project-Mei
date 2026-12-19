import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import * as THREE from "three";
import { VrmCharacter } from "./vrm";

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
      blink: 1,
      breath: 0.5,
      lookTarget: new THREE.Vector3(1, 1, 3),
      walk: { blend: 0, phase: 0 },
      sit: 0,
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
        blink: 0,
        breath: 0,
        lookTarget: new THREE.Vector3(0, 1, 3),
      walk: { blend: 0, phase: 0 },
      sit: 0,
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
      blink: 0,
      breath: 0,
      lookTarget: new THREE.Vector3(0, 1, 3),
      walk: { blend: 0, phase: 0 },
      sit: 0,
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
    blink: 0,
    breath: 0,
    lookTarget: new THREE.Vector3(0, 1, 3),
    walk: { blend, phase },
    sit: 0,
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

