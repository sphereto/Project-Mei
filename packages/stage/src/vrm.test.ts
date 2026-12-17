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
    });
    expect(Number.isFinite(character.headPosition(new THREE.Vector3()).x)).toBe(true);
  });
});
