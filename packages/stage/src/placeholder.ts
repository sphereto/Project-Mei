import * as THREE from "three";
import type { BodySegment, Character, CharacterInput } from "./character";
import { TARGET_HEIGHT_M } from "./character";

/**
 * A figure made of simple shapes. It stands in until a real model is available (assets-local/model.vrm), and it
 * exercises the same paths: breathing, head turn, eye movement, blinking and a hit-map.
 */
export class PlaceholderCharacter implements Character {
  readonly root = new THREE.Group();
  readonly label = "placeholder figure";
  /** The legs hang from pivots 0.43 m up; seating her puts those at the edge. */
  readonly seatOffsetM = 0.43;

  private readonly head = new THREE.Group();
  private readonly torso: THREE.Mesh;
  /** Legs and arms hang from pivots at the hip and shoulder so they can swing. Index 0 is the left (-x) side. */
  private readonly legs: THREE.Group[] = [];
  private readonly arms: THREE.Group[] = [];
  private readonly eyes: THREE.Mesh[] = [];
  private readonly pupils: THREE.Mesh[] = [];
  /** Vertical offset of the walk bob in meters at the figure's own scale; the stage reads it through `root`. */
  private walkBob = 0;
  private readonly disposables: Array<{ dispose(): void }> = [];

  constructor() {
    const skin = this.material(0xf2cfb6);
    const dress = this.material(0x3b4a6b);
    const apron = this.material(0xf4f1ea);
    const hair = this.material(0x5a3a2e);
    const white = this.material(0xffffff);
    const dark = this.material(0x1d1d2b);

    // Feet at y = 0, total height about 1.6 m.
    this.torso = this.mesh(new THREE.CapsuleGeometry(0.17, 0.42, 6, 16), dress);
    this.torso.position.y = 0.98;
    this.root.add(this.torso);

    const apronMesh = this.mesh(new THREE.BoxGeometry(0.22, 0.4, 0.02), apron);
    apronMesh.position.set(0, -0.02, 0.17);
    this.torso.add(apronMesh);

    const skirt = this.mesh(new THREE.CylinderGeometry(0.2, 0.34, 0.4, 24), dress);
    skirt.position.y = 0.62;
    this.root.add(skirt);

    for (const side of [-1, 1]) {
      const legPivot = new THREE.Group();
      legPivot.position.set(side * 0.09, 0.43, 0);
      const leg = this.mesh(new THREE.CapsuleGeometry(0.055, 0.34, 4, 10), skin);
      leg.position.y = -0.23;
      legPivot.add(leg);
      this.root.add(legPivot);
      this.legs.push(legPivot);

      const armPivot = new THREE.Group();
      armPivot.position.set(side * 0.25, 1.2, 0);
      armPivot.rotation.z = side * 0.12;
      const arm = this.mesh(new THREE.CapsuleGeometry(0.045, 0.4, 4, 10), skin);
      arm.position.y = -0.22;
      armPivot.add(arm);
      this.root.add(armPivot);
      this.arms.push(armPivot);
    }

    // Head group pivots at the neck so turning looks natural.
    this.head.position.set(0, 1.36, 0);
    this.root.add(this.head);
    const face = this.mesh(new THREE.SphereGeometry(0.13, 28, 20), skin);
    face.position.y = 0.12;
    this.head.add(face);
    const hairCap = this.mesh(new THREE.SphereGeometry(0.14, 28, 20, 0, Math.PI * 2, 0, Math.PI * 0.55), hair);
    hairCap.position.y = 0.135;
    this.head.add(hairCap);
    const hairBack = this.mesh(new THREE.SphereGeometry(0.134, 24, 16), hair);
    hairBack.position.set(0, 0.115, -0.05);
    this.head.add(hairBack);

    for (const side of [-1, 1]) {
      const eye = this.mesh(new THREE.SphereGeometry(0.03, 16, 12), white);
      eye.position.set(side * 0.05, 0.13, 0.105);
      this.head.add(eye);
      this.eyes.push(eye);
      const pupil = this.mesh(new THREE.SphereGeometry(0.016, 12, 10), dark);
      pupil.position.set(0, 0, 0.022);
      eye.add(pupil);
      this.pupils.push(pupil);
    }

    // Scale to the standard height (the figure above is already close; this keeps one rule for all models).
    const height = new THREE.Box3().setFromObject(this.root).getSize(new THREE.Vector3()).y;
    this.root.scale.setScalar(TARGET_HEIGHT_M / height);
  }

  private material(color: number): THREE.MeshStandardMaterial {
    const m = new THREE.MeshStandardMaterial({ color, roughness: 0.8, metalness: 0 });
    this.disposables.push(m);
    return m;
  }

  private mesh(geometry: THREE.BufferGeometry, material: THREE.Material): THREE.Mesh {
    this.disposables.push(geometry);
    return new THREE.Mesh(geometry, material);
  }

  headPosition(target: THREE.Vector3): THREE.Vector3 {
    return this.head.localToWorld(target.set(0, 0.12, 0));
  }

  update(input: CharacterInput): void {
    // Head takes most of the turn; the pupils take a little extra so the eyes lead the head.
    this.head.rotation.set(input.gaze.pitch * 0.6, input.gaze.yaw * 0.6, 0);
    for (const pupil of this.pupils) {
      pupil.position.x = THREE.MathUtils.clamp(input.gaze.yaw * 0.012, -0.012, 0.012);
      pupil.position.y = THREE.MathUtils.clamp(-input.gaze.pitch * 0.012, -0.012, 0.012);
    }
    // Walking: legs and arms swing in opposition, and the body bobs twice per cycle (once per step).
    const swing = input.walk.blend;
    const sine = Math.sin(input.walk.phase);
    // Sitting on an edge: the legs hang down and kick lazily, out of step with each other.
    const sit = input.sit;
    const floorSit = input.floorSit;
    const upright = Math.max(0, 1 - sit - floorSit);
    const kick = Math.sin(input.time * 2) * 0.12;
    // On the floor the legs stick straight out in front (a negative turn swings a hanging leg forward).
    this.legs[0]!.rotation.x = sine * 0.55 * swing * upright + (-0.2 + kick) * sit - 1.45 * floorSit;
    this.legs[1]!.rotation.x = -sine * 0.55 * swing * upright + (-0.2 - kick) * sit - 1.45 * floorSit;
    this.arms[0]!.rotation.x = -sine * 0.4 * swing;
    this.arms[1]!.rotation.x = sine * 0.4 * swing;
    this.walkBob = Math.abs(Math.cos(input.walk.phase)) * 0.025 * swing * upright;
    this.torso.position.y = 0.98 + this.walkBob;
    this.head.position.y = 1.36 + this.walkBob;
    // Asleep she folds forward from the waist; the reaction head movement is added on top of the gaze.
    this.torso.rotation.x = 0.3 * input.slump;
    this.head.rotation.x += input.emote.headPitch + 0.5 * input.slump;
    this.head.rotation.y += input.emote.headYaw;
    this.head.rotation.x += input.idle.headPitch;
    this.head.rotation.y += input.idle.headYaw;
    this.head.rotation.z = input.idle.headRoll;
    this.arms[0]!.rotation.z = -input.idle.armRaise;
    this.arms[1]!.rotation.z = input.idle.armRaise;
    // Faces: happy squints, surprise and anger widen the eyes a little.
    const { expression, weight } = input.emote;
    const squint = expression === "happy" ? 0.5 * weight : 0;
    const widen = expression === "surprised" || expression === "angry" ? 0.25 * weight : 0;
    for (const eye of this.eyes) eye.scale.y = Math.max(0.08, (1 - input.blink) * (1 - squint + widen));
    // Breathing swells the torso a little.
    this.torso.scale.set(1 + input.breath * 0.012, 1 + input.breath * 0.01, 1 + input.breath * 0.02);
  }

  /** The stand-in figure has no skeleton for a clip to drive. */
  addClip(): Promise<void> {
    return Promise.reject(new Error("the placeholder figure cannot play clips"));
  }

  clipSeconds(): null {
    return null;
  }

  resetPhysics(): void {}

  segments(): BodySegment[] {
    this.root.updateMatrixWorld(true);
    const scale = this.root.scale.x;
    const world = (x: number, y: number, z = 0) => this.root.localToWorld(new THREE.Vector3(x, y, z));
    const head = this.head.localToWorld(new THREE.Vector3(0, 0.12, 0));
    return [
      { a: head, b: this.head.localToWorld(new THREE.Vector3(0, 0.14, 0)), radius: 0.16 * scale },
      { a: world(0, 1.25), b: world(0, 0.8), radius: 0.2 * scale },
      { a: world(0, 0.8), b: world(0, 0.55), radius: 0.32 * scale },
      ...this.legs.map((pivot) => ({
        a: pivot.localToWorld(new THREE.Vector3(0, -0.03, 0)),
        b: pivot.localToWorld(new THREE.Vector3(0, -0.4, 0)),
        radius: 0.08 * scale,
      })),
      ...this.arms.map((pivot) => ({
        a: pivot.localToWorld(new THREE.Vector3(0, -0.05, 0)),
        b: pivot.localToWorld(new THREE.Vector3(0, -0.4, 0)),
        radius: 0.07 * scale,
      })),
    ];
  }

  dispose(): void {
    for (const d of this.disposables) d.dispose();
  }
}
