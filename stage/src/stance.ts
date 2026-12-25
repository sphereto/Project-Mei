// Contrapposto: she stands with her weight on one leg, hips tilted one way and shoulders the other, and now and then
// shifts to the other leg. Small angles on purpose: it should be felt more than seen.

/** How long she rests on one leg, and how long moving across takes (seconds). */
const HOLD_S = 24;
const SHIFT_S = 2.5;
/** At full weight on one leg: pelvis tilt and spine counter-tilt (radians), and the hips' sideways move (m). */
const HIP_TILT = 0.075;
const SPINE_COUNTER = 0.125;
const HIP_SHIFT_M = 0.022;
/** The free leg's knee gives just enough that its foot stays on the floor as that hip drops (radians). */
const KNEE_EASE = 0.17;
/** Tilting lifts the standing hip; lowering the pelvis by this much per radian keeps that foot on the floor (m). */
const HALF_PELVIS_M = 0.08;

export interface Stance {
  /** Positive z tilts her left hip up. */
  hipRoll: number;
  /** Added to the spine: more than the hips tilt, so the shoulders end up sloping the other way. */
  spineRoll: number;
  /** Brings the head back toward level. */
  headRoll: number;
  /** Toward her left when positive (m). */
  shift: number;
  /** How far the pelvis sits lower (m). */
  drop: number;
  /** Thigh bend of each leg; the knee bends twice as much and the ankle makes up the difference. */
  bend: { left: number; right: number };
}

/** 1 is all on her left leg, -1 all on her right. */
export function weightSide(time: number): number {
  const turn = Math.floor(time / HOLD_S);
  const side = turn % 2 === 0 ? 1 : -1;
  // She starts already settled, rather than moving across as she appears.
  if (turn === 0) return side;
  const t = Math.min((time % HOLD_S) / SHIFT_S, 1);
  return side * (2 * t * t * (3 - 2 * t) - 1);
}

/** `standing` is 1 when she is simply standing, and 0 when walking, sitting or asleep. */
export function stance(time: number, standing: number): Stance {
  const w = weightSide(time) * standing;
  return {
    hipRoll: HIP_TILT * w,
    spineRoll: -SPINE_COUNTER * w,
    headRoll: (SPINE_COUNTER - HIP_TILT) * 0.6 * w,
    shift: HIP_SHIFT_M * w,
    drop: HALF_PELVIS_M * HIP_TILT * Math.abs(w),
    bend: { left: KNEE_EASE * Math.max(0, -w), right: KNEE_EASE * Math.max(0, w) },
  };
}
