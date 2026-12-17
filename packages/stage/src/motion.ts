// Small, pure motion helpers: gaze targets, smoothing, blinking, breathing. No three.js in here so they are
// easy to test.

export interface Gaze {
  /** Radians. Positive turns toward the right of the screen. */
  yaw: number;
  /** Radians. Positive looks down. */
  pitch: number;
}

export interface GazeLimits {
  maxYaw: number;
  maxPitch: number;
  /** Virtual distance in pixels between her and the screen plane; larger means calmer movement. */
  depth: number;
}

export const DEFAULT_GAZE_LIMITS: GazeLimits = {
  maxYaw: (55 * Math.PI) / 180,
  maxPitch: (35 * Math.PI) / 180,
  depth: 500,
};

const clamp = (v: number, lo: number, hi: number): number => Math.min(hi, Math.max(lo, v));

/**
 * Where should she look to face the cursor? Coordinates are CSS pixels, y pointing down. With no cursor
 * (outside the window, or unknown) she looks straight ahead.
 */
export function gazeToward(
  head: { x: number; y: number },
  cursor: { x: number; y: number } | null,
  limits: GazeLimits = DEFAULT_GAZE_LIMITS,
): Gaze {
  if (!cursor) return { yaw: 0, pitch: 0 };
  const yaw = Math.atan2(cursor.x - head.x, limits.depth);
  const pitch = Math.atan2(cursor.y - head.y, limits.depth);
  return {
    yaw: clamp(yaw, -limits.maxYaw, limits.maxYaw),
    pitch: clamp(pitch, -limits.maxPitch, limits.maxPitch),
  };
}

/** One value that eases toward a target without overshooting (critically damped spring). */
export class Smoothed {
  value: number;
  private velocity = 0;

  constructor(initial = 0) {
    this.value = initial;
  }

  /**
   * Advances by `dt` seconds. `omega` is the stiffness: about 10 settles in roughly half a second.
   * Uses the exact solution, so it is stable for any `dt`, including the very long frames of the SLEEP tier.
   */
  step(target: number, dt: number, omega: number): number {
    const x = this.value - target;
    const decay = Math.exp(-omega * dt);
    const temp = (this.velocity + omega * x) * dt;
    this.value = target + (x + temp) * decay;
    this.velocity = (this.velocity - omega * temp) * decay;
    return this.value;
  }
}

/** Produces blink amounts from 0 (open) to 1 (closed). Random intervals come from an injected generator. */
export class BlinkScheduler {
  private timer: number;
  private phase: "waiting" | "closing" | "closed" | "opening" = "waiting";
  private phaseTime = 0;
  private pendingSecondBlink = false;

  static readonly CLOSE_S = 0.07;
  static readonly HOLD_S = 0.04;
  static readonly OPEN_S = 0.12;

  constructor(private readonly random: () => number = Math.random) {
    this.timer = this.nextInterval();
  }

  private nextInterval(): number {
    return 2 + this.random() * 4; // 2 to 6 seconds
  }

  /** Advances by `dt` seconds and returns the current eyelid closure. */
  update(dt: number): number {
    // A long frame (low-power tiers) must not skip a whole blink silently; handle it in small steps.
    let remaining = Math.min(dt, 1);
    let amount = this.currentAmount();
    while (remaining > 0) {
      const step = Math.min(remaining, 0.02);
      remaining -= step;
      amount = this.advance(step);
    }
    return amount;
  }

  private currentAmount(): number {
    switch (this.phase) {
      case "waiting":
        return 0;
      case "closing":
        return Math.min(1, this.phaseTime / BlinkScheduler.CLOSE_S);
      case "closed":
        return 1;
      case "opening":
        return Math.max(0, 1 - this.phaseTime / BlinkScheduler.OPEN_S);
    }
  }

  private advance(dt: number): number {
    this.phaseTime += dt;
    switch (this.phase) {
      case "waiting":
        this.timer -= dt;
        if (this.timer <= 0) this.enter("closing");
        break;
      case "closing":
        if (this.phaseTime >= BlinkScheduler.CLOSE_S) this.enter("closed");
        break;
      case "closed":
        if (this.phaseTime >= BlinkScheduler.HOLD_S) this.enter("opening");
        break;
      case "opening":
        if (this.phaseTime >= BlinkScheduler.OPEN_S) {
          if (this.pendingSecondBlink) {
            this.pendingSecondBlink = false;
            this.enter("closing");
          } else {
            this.timer = this.nextInterval();
            this.enter("waiting");
          }
        }
        break;
    }
    return this.currentAmount();
  }

  private enter(phase: "waiting" | "closing" | "closed" | "opening"): void {
    this.phase = phase;
    this.phaseTime = 0;
    // One blink in six is a quick double blink.
    if (phase === "closing" && !this.pendingSecondBlink && this.random() < 1 / 6) {
      this.pendingSecondBlink = true;
    }
  }
}

/** Slow breathing wave, 0 to 1, about 15 breaths a minute. */
export function breathing(timeSeconds: number): number {
  return 0.5 - 0.5 * Math.cos((2 * Math.PI * timeSeconds) / 4);
}
