import * as THREE from "three";
import { GLTFLoader } from "three/examples/jsm/loaders/GLTFLoader.js";
import { VRMHumanBoneName, VRMLoaderPlugin, VRMUtils, type VRM } from "@pixiv/three-vrm";
import type { BodySegment, Character, CharacterInput } from "./character";
import { createVRMAnimationClip, VRMAnimationLoaderPlugin, VRMLookAtQuaternionProxy, type VRMAnimation } from "@pixiv/three-vrm-animation";
import { LOOPING, type ClipLayer, type ClipSlot } from "./clips";
import { TARGET_HEIGHT_M } from "./character";
import { EXPRESSIONS } from "./reactions";
import { handPose } from "./hands";
import { stance } from "./stance";

/** Pairs of humanoid bones that form the hit-map capsules, with a radius in meters at the model's natural scale. */
const BODY_PAIRS: Array<[VRMHumanBoneName, VRMHumanBoneName, number]> = [
  ["hips", "spine", 0.16],
  ["spine", "chest", 0.16],
  ["chest", "neck", 0.15],
  ["leftUpperArm", "leftLowerArm", 0.055],
  ["leftLowerArm", "leftHand", 0.05],
  ["rightUpperArm", "rightLowerArm", 0.055],
  ["rightLowerArm", "rightHand", 0.05],
  ["leftUpperLeg", "leftLowerLeg", 0.085],
  ["leftLowerLeg", "leftFoot", 0.07],
  ["rightUpperLeg", "rightLowerLeg", 0.085],
  ["rightLowerLeg", "rightFoot", 0.07],
];

/** How far the upper arms drop from the T-pose, in radians (about 76 degrees), so the hands rest by her sides. */
const ARM_DROP = 1.33;
/** A straight arm looks stiff: the elbows bend a little, bringing the hands slightly forward (radians). */
const ELBOW_EASE = 0.22;
/** Walk cycle sizes, in radians (bones) and fractions of leg length (bob). */
const LEG_SWING = 0.5;
const KNEE_BEND = 0.7;
const ARM_SWING = 0.35;
const HIP_BOB = 0.012;
/** Sitting on an edge: thigh forward, shin down, a little kicking (radians). */
const SIT_THIGH = 1.45;
const SIT_KNEE = 1.4;
const SIT_KICK = 0.15;
/** Sitting on the floor: thighs forward, knees a little bent. */
const FLOOR_THIGH = 1.45;
const FLOOR_KNEE = 0.35;
/** Asleep: the spine and head fold forward (radians). */
/** Hip to ankle on a character of standard height, for keeping the feet still in a weight shift. */
const LEG_LENGTH_M = 0.8;
/** A wave: how far above level the upper arm goes, how much the elbow bends, and how far the forearm swings. */
const WAVE_LIFT = 0.15;
const WAVE_BEND = 1.25;
const WAVE_SWING = 0.4;
const SLUMP_SPINE = 0.3;
const SLUMP_HEAD = 0.5;
const MAX_PHYSICS_STEP_S = 1 / 30;
const MAX_PHYSICS_ELAPSED_S = 0.1;

/** The bones the code pose sets afresh every frame. */
const POSED_BONES: VRMHumanBoneName[] = [
  "head",
  "neck",
  "hips",
  "leftFoot",
  "rightFoot",
  "spine",
  "chest",
  "leftUpperArm",
  "rightUpperArm",
  "leftLowerArm",
  "rightLowerArm",
  "leftUpperLeg",
  "rightUpperLeg",
  "leftLowerLeg",
  "rightLowerLeg",
  ...handPose("left", 1, 0).map((h) => h.bone),
  ...handPose("right", 1, 0).map((h) => h.bone),
];
const POSED: ReadonlySet<string> = new Set(POSED_BONES);

/** A loaded clip, ready to sample: one reader per bone it moves. */
interface BoneClip {
  seconds: number;
  turns: { node: THREE.Object3D; name: string; at: THREE.Interpolant }[];
  hips: { node: THREE.Object3D; at: THREE.Interpolant } | null;
}

export class VrmCharacter implements Character {
  private readonly clips = new Map<ClipSlot, BoneClip>();
  readonly root = new THREE.Group();
  readonly label: string;
  private readonly lookAtTarget = new THREE.Object3D();
  private readonly scale: number;
  /** Where the hips sit when standing, so the walk bob can be added to it. */
  private readonly hipsRest: { x: number; y: number } | null;
  readonly seatOffsetM: number;
  /**
   * The pose numbers below are written for VRM 1.0. A 0.x model faces the other way inside, so its bones read
   * rotations about x and z mirrored (arms would go up instead of down). This is -1 for 0.x, 1 otherwise.
   */
  private readonly mirror: 1 | -1;

  private constructor(private readonly vrm: VRM, label: string) {
    this.label = label;
    this.mirror = (vrm.meta as { metaVersion?: string }).metaVersion === "0" ? -1 : 1;
    this.root.add(vrm.scene);
    this.root.add(this.lookAtTarget);
    if (vrm.lookAt) vrm.lookAt.target = this.lookAtTarget;

    // Normalize to the standard height so hit-map sizes and screen placement behave the same for any model.
    const box = new THREE.Box3().setFromObject(vrm.scene);
    const height = box.getSize(new THREE.Vector3()).y;
    this.scale = height > 0 ? TARGET_HEIGHT_M / height : 1;
    this.root.scale.setScalar(this.scale);
    // Stand on y = 0.
    vrm.scene.position.y -= box.min.y;
    const hips = vrm.humanoid.getNormalizedBoneNode("hips");
    this.hipsRest = hips ? { x: hips.position.x, y: hips.position.y } : null;
    // How high the pelvis is above the feet when standing (the root is at the origin here), less a little so she
    // sits on the edge rather than with the hip joint on it.
    this.root.updateMatrixWorld(true);
    this.seatOffsetM = hips ? Math.max(0, hips.getWorldPosition(new THREE.Vector3()).y - 0.05) : TARGET_HEIGHT_M * 0.5;
  }

  /** Parses a .vrm file (VRM 0.x or 1.0). Throws if the file is not a valid VRM. */
  static async fromBuffer(buffer: ArrayBuffer): Promise<VrmCharacter> {
    const loader = new GLTFLoader();
    loader.register((parser) => new VRMLoaderPlugin(parser));
    const gltf = await loader.parseAsync(buffer, "");
    const vrm = gltf.userData["vrm"] as VRM | undefined;
    if (!vrm) throw new Error("file loaded but contains no VRM data");

    VRMUtils.removeUnnecessaryVertices(gltf.scene);
    VRMUtils.combineSkeletons(gltf.scene);
    VRMUtils.rotateVRM0(vrm); // VRM 0.x faces the other way; this makes both versions face the camera
    for (const object of vrm.scene.children) object.traverse((o) => (o.frustumCulled = false));

    const meta = vrm.meta as { name?: string; metaVersion?: string };
    const name = meta.name ?? "unnamed model";
    return new VrmCharacter(vrm, `VRM ${meta.metaVersion ?? "?"}: ${name}`);
  }

  clipSeconds(slot: ClipSlot): number | null {
    return this.clips.get(slot)?.seconds ?? null;
  }

  async addClip(slot: ClipSlot, buffer: ArrayBuffer): Promise<void> {
    const loader = new GLTFLoader();
    loader.register((parser) => new VRMAnimationLoaderPlugin(parser));
    const gltf = await loader.parseAsync(buffer, "");
    const animation = (gltf.userData["vrmAnimations"] as VRMAnimation[] | undefined)?.[0];
    if (!animation) throw new Error("not a VRM animation (.vrma) file");
    // The library wants to find this on the model before it builds a clip.
    if (this.vrm.lookAt && !this.vrm.scene.getObjectByName("lookAtProxy")) {
      const proxy = new VRMLookAtQuaternionProxy(this.vrm.lookAt);
      proxy.name = "lookAtProxy";
      this.vrm.scene.add(proxy);
    }
    // This fits the clip to the model: hip movement scaled to her size, and mirrored for a 0.x model.
    const clip = createVRMAnimationClip(animation, this.vrm);

    const names = new Map<string, string>();
    for (const name of Object.values(VRMHumanBoneName)) {
      const node = this.vrm.humanoid.getNormalizedBoneNode(name);
      if (node) names.set(node.name, name);
    }
    const bones: BoneClip = { seconds: clip.duration, turns: [], hips: null };
    for (const track of clip.tracks) {
      const [nodeName, property] = [track.name.slice(0, track.name.lastIndexOf(".")), track.name.slice(track.name.lastIndexOf(".") + 1)];
      const name = names.get(nodeName);
      const node = name ? this.vrm.humanoid.getNormalizedBoneNode(name as VRMHumanBoneName) : null;
      if (!name || !node) continue; // expressions and eye direction are not taken from clips
      // `createInterpolant` is how three.js reads a track at a time; its type definitions leave it out.
      const at = (track as unknown as { createInterpolant(): THREE.Interpolant }).createInterpolant();
      if (property === "quaternion") bones.turns.push({ node, name, at });
      else if (property === "position" && name === "hips") bones.hips = { node, at };
    }
    if (bones.turns.length === 0) throw new Error("the clip moves none of her bones");
    this.clips.set(slot, bones);
  }

  /** Blends the clips over the pose just made. Bones a clip does not mention are left as they are. */
  private applyClips(layers: ClipLayer[], gaze: { yaw: number; pitch: number }): void {
    const turn = new THREE.Quaternion();
    const look = new THREE.Quaternion();
    const spot = new THREE.Vector3();
    for (const layer of layers) {
      const clip = this.clips.get(layer.slot);
      if (!clip) continue;
      const time = LOOPING.has(layer.slot) && clip.seconds > 0 ? layer.time % clip.seconds : Math.min(layer.time, clip.seconds);
      for (const { node, name, at } of clip.turns) {
        turn.fromArray(at.evaluate(time) as unknown as number[]);
        // She keeps watching the pointer: her share of the turn is added to what the clip does with her head.
        const share = name === "head" ? 0.35 : name === "neck" ? 0.15 : 0;
        if (share) turn.multiply(look.setFromEuler(new THREE.Euler(this.mirror * gaze.pitch * share, gaze.yaw * share, 0)));
        node.quaternion.slerp(turn, layer.weight);
      }
      // Sitting and dangling are placed by the Stage, so a clip's hip height would move her twice.
      if (clip.hips && layer.slot !== "sit.edge" && layer.slot !== "held.dangle") {
        clip.hips.node.position.lerp(spot.fromArray(clip.hips.at.evaluate(time) as unknown as number[]), layer.weight);
      }
    }
  }

  headPosition(target: THREE.Vector3): THREE.Vector3 {
    const head = this.vrm.humanoid.getNormalizedBoneNode("head");
    this.root.updateMatrixWorld(true);
    return head ? head.getWorldPosition(target) : target.set(0, TARGET_HEIGHT_M * 0.9, 0);
  }

  update(input: CharacterInput): void {
    const { humanoid, expressionManager } = this.vrm;
    // Head and neck share the turn; the model's own look-at handles the eyes.
    const head = humanoid.getNormalizedBoneNode("head");
    const neck = humanoid.getNormalizedBoneNode("neck");
    const { emote, slump, idle } = input;
    const standing = Math.max(0, 1 - input.walk.blend - input.sit - input.floorSit - slump);
    const pose = stance(input.time, standing);
    if (head) {
      head.rotation.set(
        input.gaze.pitch * 0.35 + emote.headPitch * 0.7 + SLUMP_HEAD * slump + idle.headPitch * 0.7,
        input.gaze.yaw * 0.35 + emote.headYaw * 0.7 + idle.headYaw * 0.7,
        idle.headRoll * 0.7 + pose.headRoll,
      );
    }
    if (neck) {
      neck.rotation.set(
        input.gaze.pitch * 0.15 + (emote.headPitch + idle.headPitch) * 0.3,
        input.gaze.yaw * 0.15 + (emote.headYaw + idle.headYaw) * 0.3,
        idle.headRoll * 0.4,
      );
    }

    // Rest pose: arms down at the sides instead of the T-pose the file is saved in (animations replace this).
    const leftArm = humanoid.getNormalizedBoneNode("leftUpperArm");
    const rightArm = humanoid.getNormalizedBoneNode("rightUpperArm");
    if (leftArm) leftArm.rotation.z = -ARM_DROP + idle.armRaise;
    if (rightArm) rightArm.rotation.z = ARM_DROP - idle.armRaise - emote.wave * (ARM_DROP + WAVE_LIFT);

    this.applyWalk(input.walk.blend, input.walk.phase, input.sit, input.floorSit, input.time);

    // A wave: the right arm is up (above), and the forearm swings from the elbow.
    const forearm = humanoid.getNormalizedBoneNode("rightLowerArm");
    if (forearm) {
      forearm.rotation.set(0, ELBOW_EASE * (1 - emote.wave), emote.wave * (-WAVE_BEND + WAVE_SWING * emote.swing));
    }
    const otherForearm = humanoid.getNormalizedBoneNode("leftLowerArm");
    if (otherForearm) otherForearm.rotation.set(0, -ELBOW_EASE, 0);

    // Hands: the waving one opens out.
    for (const hand of [...handPose("left", 1, input.time), ...handPose("right", 1 - emote.wave, input.time)]) {
      humanoid.getNormalizedBoneNode(hand.bone)?.rotation.set(0, hand.y, hand.z);
    }

    // A weight shift: the hips move sideways and the legs lean back the other way, so the feet stay where they are.
    const hips = humanoid.getNormalizedBoneNode("hips");
    if (hips && this.hipsRest) {
      // A 0.x model is turned round inside, so sideways is mirrored too.
      hips.position.x = this.hipsRest.x + (this.mirror * (idle.hipsShift + pose.shift)) / this.scale;
    }
    const lean = -(idle.hipsShift + pose.shift) / LEG_LENGTH_M;
    // The legs hang from the hips, so they undo the hips' tilt to stay under her.
    for (const side of ["left", "right"] as const) {
      const leg = humanoid.getNormalizedBoneNode(`${side}UpperLeg`);
      const knee = humanoid.getNormalizedBoneNode(`${side}LowerLeg`);
      const foot = humanoid.getNormalizedBoneNode(`${side}Foot`);
      const bend = pose.bend[side];
      if (leg) {
        leg.rotation.z = lean - pose.hipRoll;
        leg.rotation.x -= bend;
      }
      if (knee) knee.rotation.x += 2 * bend;
      if (foot) foot.rotation.set(-bend, 0, -lean);
    }
    if (hips) {
      hips.rotation.set(0, 0, pose.hipRoll);
      // `applyWalk` set the height afresh above, so this does not add up.
      hips.position.y -= pose.drop / this.scale;
    }

    // Breathing: a slight chest lift. Asleep, the whole spine folds forward as well.
    const spine = humanoid.getNormalizedBoneNode("spine");
    if (spine) spine.rotation.set(SLUMP_SPINE * slump, 0, idle.spineRoll + pose.spineRoll);
    const chest = humanoid.getNormalizedBoneNode("chest") ?? spine;
    if (chest) chest.rotation.x = -input.breath * 0.015 + idle.chestPitch + (chest === spine ? SLUMP_SPINE * slump : 0);

    if (this.mirror === -1) this.mirrorPose();
    // Every bone is set from the code pose first, so a clip that ends or fades leaves nothing behind.
    this.resetUnposed();
    this.applyClips(input.clips, input.gaze);

    this.lookAtTarget.position.copy(input.lookTarget);
    this.root.worldToLocal(this.lookAtTarget.position);
    expressionManager?.setValue("blink", input.blink);
    expressionManager?.setValue("aa", input.mouth);
    for (const name of EXPRESSIONS) {
      // VRM 0.x has no standard "surprised" face; models that have one carry it as a custom "Surprised".
      const custom = name.charAt(0).toUpperCase() + name.slice(1);
      const own = expressionManager?.getExpression?.(custom) ? custom : name;
      const reacting = name === emote.expression ? emote.weight : 0;
      // An idle smile shows only as far as no reaction is using the face.
      const smile = name === "relaxed" && !emote.expression ? idle.smile : 0;
      expressionManager?.setValue(own, reacting + smile);
    }

    // Advance physics in small steps. One long step (a slow render tier, a stalled frame) makes spring bones
    // overshoot wildly, and a huge one can fling the hair.
    const elapsed = Math.min(input.dt, MAX_PHYSICS_ELAPSED_S);
    const steps = Math.max(1, Math.ceil(elapsed / MAX_PHYSICS_STEP_S));
    for (let i = 0; i < steps; i++) this.vrm.update(elapsed / steps);
  }

  /** Returns the bones only clips move to rest. Without this they would stay where the last clip left them. */
  private resetUnposed(): void {
    for (const clip of this.clips.values()) {
      for (const { node, name } of clip.turns) if (!POSED.has(name)) node.quaternion.identity();
      if (clip.hips && this.hipsRest) clip.hips.node.position.z = 0;
    }
  }

  /** Flips x and z on every bone `update` poses. All of them are set afresh each frame, so this never adds up. */
  private mirrorPose(): void {
    // A set, because a model without a chest must not have its spine flipped twice.
    const nodes = new Set(POSED_BONES.map((name) => this.vrm.humanoid.getNormalizedBoneNode(name)));
    for (const node of nodes) {
      if (!node) continue;
      node.rotation.x = -node.rotation.x;
      node.rotation.z = -node.rotation.z;
    }
  }

  /**
   * A simple procedural walk: thighs swing in opposition, knees bend as each leg passes through, arms swing against
   * the legs, and the hips dip once per step. Normalized bones all share one rest pose, so the same numbers work for
   * every model. Real animation clips replace this later (Slice 4).
   *
   * Rotation sign: on a bone that hangs down, a negative rotation about x swings it forward (toward the viewer).
   */
  private applyWalk(blend: number, phase: number, sit: number, floorSit: number, time: number): void {
    const bone = (name: VRMHumanBoneName) => this.vrm.humanoid.getNormalizedBoneNode(name);
    const sides = [
      { thigh: bone("leftUpperLeg"), knee: bone("leftLowerLeg"), upperArm: bone("leftUpperArm"), offset: 0 },
      { thigh: bone("rightUpperLeg"), knee: bone("rightLowerLeg"), upperArm: bone("rightUpperArm"), offset: Math.PI },
    ];
    for (const [i, side] of sides.entries()) {
      const angle = phase + side.offset;
      const swing = Math.sin(angle);
      const standing = Math.max(0, 1 - sit - floorSit);
      const kick = Math.sin(time * 1.8 + side.offset) * SIT_KICK;
      if (side.thigh) side.thigh.rotation.x = -swing * LEG_SWING * blend * standing - SIT_THIGH * sit - FLOOR_THIGH * floorSit;
      // The knee bends while the leg swings forward (the foot is lifted), and stays straight otherwise.
      if (side.knee) {
        side.knee.rotation.x =
          Math.max(0, Math.cos(angle)) * KNEE_BEND * blend * standing + (SIT_KNEE + kick) * sit + FLOOR_KNEE * floorSit;
      }
      // Arms swing against the leg on the same side. `upperArm` rotation.z (the arm drop) is set elsewhere.
      if (side.upperArm) {
        side.upperArm.rotation.x = (i === 0 ? 1 : -1) * Math.sin(phase) * ARM_SWING * blend * standing;
      }
    }
    const hips = bone("hips");
    if (hips && this.hipsRest !== null) {
      hips.position.y = this.hipsRest.y - Math.abs(Math.cos(phase)) * HIP_BOB * blend * Math.max(0, 1 - sit - floorSit);
    }
  }

  resetPhysics(): void {
    this.root.updateMatrixWorld(true);
    this.vrm.springBoneManager?.reset();
  }

  segments(): BodySegment[] {
    this.root.updateMatrixWorld(true);
    const scale = this.root.scale.x; // only the height normalization; world units are meters
    const result: BodySegment[] = [];
    for (const [from, to, radius] of BODY_PAIRS) {
      const a = this.vrm.humanoid.getNormalizedBoneNode(from);
      const b = this.vrm.humanoid.getNormalizedBoneNode(to);
      if (!a || !b) continue; // optional bones may be missing
      result.push({
        a: a.getWorldPosition(new THREE.Vector3()),
        b: b.getWorldPosition(new THREE.Vector3()),
        radius: radius * scale,
      });
    }
    const head = this.vrm.humanoid.getNormalizedBoneNode("head");
    if (head) {
      const base = head.getWorldPosition(new THREE.Vector3());
      const top = base.clone().add(new THREE.Vector3(0, 0.12 * scale, 0));
      result.push({ a: base, b: top, radius: 0.14 * scale });
    }
    return result;
  }

  dispose(): void {
    VRMUtils.deepDispose(this.vrm.scene);
  }
}
