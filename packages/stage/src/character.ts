import type * as THREE from "three";
import type { ClipLayer, ClipSlot } from "./clips";
import type { IdlePose } from "./idle";
import type { Emote } from "./reactions";

/** What the stage tells a character every frame. */
export interface CharacterInput {
  /** Seconds since the previous update. */
  dt: number;
  /** Seconds since start, for slow cycles. */
  time: number;
  /** Where to look, in radians. */
  gaze: { yaw: number; pitch: number };
  /** 0 open to 1 closed. */
  blink: number;
  /** 0 (shut) to 1, while she speaks. */
  mouth: number;
  /** 0 to 1 breathing wave. */
  breath: number;
  /** World-space point to look at, for models with their own eye tracking. */
  lookTarget: THREE.Vector3;
  /** How she is moving along the floor. */
  walk: WalkInput;
  /** 0 standing to 1 sitting on an edge (thighs forward, lower legs hanging, a little kicking). */
  sit: number;
  /** 0 on her feet to 1 sitting on the floor with her legs out in front of her. */
  floorSit: number;
  /** 0 upright to 1 slumped and asleep (eyes closed, head down). Used on top of `floorSit`. */
  slump: number;
  /** A reaction in progress: expression, head movement and hop. */
  emote: Emote;
  /** Small movements while nothing else is going on. */
  idle: IdlePose;
  /** Animation clips to lay over the pose made in code. */
  clips: ClipLayer[];
}

/** Locomotion state for the walk cycle. */
export interface WalkInput {
  /** 0 standing to 1 fully walking, eased so the legs blend in and out instead of snapping. */
  blend: number;
  /** Walk cycle angle in radians; advances with distance walked so the feet do not slide. */
  phase: number;
}

/** A body segment in world space; the stage projects these to screen to build the hit-map. */
export interface BodySegment {
  a: THREE.Vector3;
  b: THREE.Vector3;
  /** Radius in world units. The stage's world units are meters, so physics runs at real-world scale. */
  radius: number;
}

/** Anything that can stand on the stage: the placeholder figure or a loaded VRM. */
export interface Character {
  readonly root: THREE.Object3D;
  /** Human-readable description for the debug HUD. */
  readonly label: string;
  /** How far below the seated hip the feet are standing, in meters: lower her root by this much to seat her on an edge. */
  readonly seatOffsetM: number;
  /** World position of the head, used as the gaze origin. */
  headPosition(target: THREE.Vector3): THREE.Vector3;
  update(input: CharacterInput): void;
  /** Reads a .vrma file into a slot. Throws if it cannot be used. */
  addClip(slot: ClipSlot, buffer: ArrayBuffer): Promise<void>;
  /** How long the clip in a slot lasts, or null when the slot is empty. */
  clipSeconds(slot: ClipSlot): number | null;
  /** Forget physics history. Call after moving the character, or hair and cloth would be flung to catch up. */
  resetPhysics(): void;
  segments(): BodySegment[];
  dispose(): void;
}

/** The height every character is scaled to, in meters. */
export const TARGET_HEIGHT_M = 1.6;
