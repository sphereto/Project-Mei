// A relaxed hand. Fingers that bend alike look like a mannequin's, so each gets its own curl and direction.

export type Side = "left" | "right";

/**
 * Per finger: the bend of each joint from the knuckle out, and how far it fans out (positive is toward the thumb),
 * in radians. The curl grows from index to little finger; middle and ring stay close together.
 */
const FINGERS = [
  { name: "Index", curl: [0.14, 0.24, 0.14], fan: 0.11 },
  { name: "Middle", curl: [0.27, 0.36, 0.2], fan: 0.01 },
  { name: "Ring", curl: [0.39, 0.47, 0.26], fan: -0.04 },
  { name: "Little", curl: [0.5, 0.58, 0.32], fan: -0.16 },
] as const;
const JOINTS = ["Proximal", "Intermediate", "Distal"] as const;
/** The wrist turns in toward the leg. */
const WRIST = 0.2;
/** The thumb rests toward the index finger. Per joint: turn toward the index, and bend. */
const THUMB = [
  { joint: "Metacarpal", turn: 0.1, curl: 0.06 },
  { joint: "Proximal", turn: 0.16, curl: 0.1 },
  { joint: "Distal", turn: 0.14, curl: 0.1 },
] as const;
/** Two identical hands look posed: the right one rests a little looser. */
const LOOSENESS: Record<Side, number> = { left: 1, right: 0.82 };
/** A slow drift in the curl, later in each finger along, so the hand never freezes. */
const DRIFT = 0.09;
const DRIFT_SPEED = 0.9;

export interface HandBone {
  bone: `${Side}${"Hand" | `${(typeof FINGERS)[number]["name"]}${(typeof JOINTS)[number]}` | `Thumb${(typeof THUMB)[number]["joint"]}`}`;
  /** Rotation about y (fanning) and z (bending) on the model's normalized bones. */
  y: number;
  z: number;
}

/** `relaxed` is 1 at rest and 0 for an open hand, as when waving. `time` is in seconds. */
export function handPose(side: Side, relaxed: number, time: number): HandBone[] {
  // The two hands are mirror images.
  const sign = side === "left" ? -1 : 1;
  const ease = relaxed * LOOSENESS[side];
  const pose: HandBone[] = [{ bone: `${side}Hand`, y: 0, z: sign * WRIST * relaxed }];
  FINGERS.forEach((finger, i) => {
    const drift = 1 + DRIFT * Math.sin(time * DRIFT_SPEED - i * 0.6 + (side === "left" ? 0 : 2));
    JOINTS.forEach((joint, j) => {
      pose.push({
        bone: `${side}${finger.name}${joint}`,
        // Only the knuckle fans out.
        y: j === 0 ? sign * finger.fan : 0,
        z: sign * (finger.curl[j] ?? 0) * ease * drift,
      });
    });
  });
  for (const { joint, turn, curl } of THUMB) {
    pose.push({ bone: `${side}Thumb${joint}`, y: -sign * turn * ease, z: sign * curl * ease });
  }
  return pose;
}
