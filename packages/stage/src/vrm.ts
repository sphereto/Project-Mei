import * as THREE from "three";
import { GLTFLoader } from "three/examples/jsm/loaders/GLTFLoader.js";
import { VRMLoaderPlugin, VRMUtils, type VRM, type VRMHumanBoneName } from "@pixiv/three-vrm";
import type { BodySegment, Character, CharacterInput } from "./character";
import { TARGET_HEIGHT_M } from "./character";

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

/** How far the upper arms drop from the T-pose, in radians (about 66 degrees). */
const ARM_DROP = 1.15;
const MAX_PHYSICS_STEP_S = 1 / 30;
const MAX_PHYSICS_ELAPSED_S = 0.1;

export class VrmCharacter implements Character {
  readonly root = new THREE.Group();
  readonly label: string;
  private readonly lookAtTarget = new THREE.Object3D();
  private readonly scale: number;

  private constructor(private readonly vrm: VRM, label: string) {
    this.label = label;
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
    if (head) head.rotation.set(input.gaze.pitch * 0.35, input.gaze.yaw * 0.35, 0);
    if (neck) neck.rotation.set(input.gaze.pitch * 0.15, input.gaze.yaw * 0.15, 0);

    // Rest pose: arms down at the sides instead of the T-pose the file is saved in (animations replace this).
    const leftArm = humanoid.getNormalizedBoneNode("leftUpperArm");
    const rightArm = humanoid.getNormalizedBoneNode("rightUpperArm");
    if (leftArm) leftArm.rotation.z = -ARM_DROP;
    if (rightArm) rightArm.rotation.z = ARM_DROP;

    // Breathing: a slight chest lift.
    const chest = humanoid.getNormalizedBoneNode("chest") ?? humanoid.getNormalizedBoneNode("spine");
    if (chest) chest.rotation.x = -input.breath * 0.015;

    this.lookAtTarget.position.copy(input.lookTarget);
    this.root.worldToLocal(this.lookAtTarget.position);
    expressionManager?.setValue("blink", input.blink);

    // Advance physics in small steps. One long step (a slow render tier, a stalled frame) makes spring bones
    // overshoot wildly, and a huge one can fling the hair.
    const elapsed = Math.min(input.dt, MAX_PHYSICS_ELAPSED_S);
    const steps = Math.max(1, Math.ceil(elapsed / MAX_PHYSICS_STEP_S));
    for (let i = 0; i < steps; i++) this.vrm.update(elapsed / steps);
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
