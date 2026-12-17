// Graphics presets and render tiers (ADR-0035, docs/architecture/graphics-presets.md).

export type Tier = "ACTIVE" | "IDLE" | "RESTING" | "SLEEP" | "SUSPENDED";
export type Quality = "low" | "medium" | "high";

export interface Preset {
  /** Frames per second to draw at, per tier. 0 means do not draw. */
  fps: Record<Tier, number>;
  /** Multiplier on the device pixel ratio. */
  renderScale: number;
  antialias: boolean;
}

export const PRESETS: Record<Quality, Preset> = {
  low: {
    fps: { ACTIVE: 30, IDLE: 15, RESTING: 8, SLEEP: 3, SUSPENDED: 0 },
    renderScale: 0.75,
    antialias: false,
  },
  medium: {
    fps: { ACTIVE: 60, IDLE: 30, RESTING: 15, SLEEP: 5, SUSPENDED: 0 },
    renderScale: 1,
    antialias: true,
  },
  high: {
    fps: { ACTIVE: 60, IDLE: 30, RESTING: 20, SLEEP: 8, SUSPENDED: 0 },
    renderScale: 1,
    antialias: true,
  },
};

/** `auto` resolves to `medium` for now; a capability probe can replace this later. */
export function resolveQuality(setting: string | null | undefined): Quality {
  if (setting === "low" || setting === "medium" || setting === "high") return setting;
  return "medium";
}

// How long things must stay calm before dropping to the next tier (milliseconds).
export const CALM_TO_IDLE_MS = 3_000;
export const CALM_TO_RESTING_MS = 30_000;
export const CALM_TO_SLEEP_MS = 300_000;

export interface TierSignals {
  /** Window hidden, or a full-screen app is in front. */
  hidden: boolean;
  /** Pointer close to her, or a click / reaction in progress. */
  engaged: boolean;
}

/**
 * Chooses the render tier. Going up (to ACTIVE) is immediate; going down needs calm for a few seconds, so a
 * cursor that briefly leaves does not make her stutter.
 */
export class TierGovernor {
  private lastEngagedMs: number;

  constructor(startMs: number) {
    this.lastEngagedMs = startMs;
  }

  update(nowMs: number, signals: TierSignals): Tier {
    if (signals.hidden) return "SUSPENDED";
    if (signals.engaged) this.lastEngagedMs = nowMs;
    const calmMs = nowMs - this.lastEngagedMs;
    if (calmMs < CALM_TO_IDLE_MS) return "ACTIVE";
    if (calmMs < CALM_TO_RESTING_MS) return "IDLE";
    if (calmMs < CALM_TO_SLEEP_MS) return "RESTING";
    return "SLEEP";
  }
}
