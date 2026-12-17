import { describe, expect, it } from "vitest";
import {
  CALM_TO_IDLE_MS,
  CALM_TO_RESTING_MS,
  CALM_TO_SLEEP_MS,
  PRESETS,
  TierGovernor,
  resolveQuality,
} from "./presets";

describe("resolveQuality", () => {
  it("accepts the three presets and defaults everything else to medium", () => {
    expect(resolveQuality("low")).toBe("low");
    expect(resolveQuality("high")).toBe("high");
    expect(resolveQuality("auto")).toBe("medium");
    expect(resolveQuality("potato")).toBe("medium");
    expect(resolveQuality(null)).toBe("medium");
  });
});

describe("PRESETS", () => {
  it("never draws faster when she is calmer, and never draws while suspended", () => {
    for (const preset of Object.values(PRESETS)) {
      const f = preset.fps;
      expect(f.ACTIVE).toBeGreaterThanOrEqual(f.IDLE);
      expect(f.IDLE).toBeGreaterThanOrEqual(f.RESTING);
      expect(f.RESTING).toBeGreaterThanOrEqual(f.SLEEP);
      expect(f.SLEEP).toBeGreaterThan(0);
      expect(f.SUSPENDED).toBe(0);
    }
  });

  it("gets cheaper from high to low", () => {
    expect(PRESETS.low.fps.ACTIVE).toBeLessThan(PRESETS.medium.fps.ACTIVE);
    expect(PRESETS.low.renderScale).toBeLessThan(PRESETS.medium.renderScale);
  });
});

describe("TierGovernor", () => {
  const calm = { hidden: false, engaged: false };
  const busy = { hidden: false, engaged: true };

  it("starts ACTIVE and settles down as calm time passes", () => {
    const g = new TierGovernor(0);
    expect(g.update(0, calm)).toBe("ACTIVE");
    expect(g.update(CALM_TO_IDLE_MS - 1, calm)).toBe("ACTIVE");
    expect(g.update(CALM_TO_IDLE_MS, calm)).toBe("IDLE");
    expect(g.update(CALM_TO_RESTING_MS, calm)).toBe("RESTING");
    expect(g.update(CALM_TO_SLEEP_MS, calm)).toBe("SLEEP");
  });

  it("jumps straight back to ACTIVE when engaged", () => {
    const g = new TierGovernor(0);
    expect(g.update(CALM_TO_SLEEP_MS, calm)).toBe("SLEEP");
    expect(g.update(CALM_TO_SLEEP_MS + 10, busy)).toBe("ACTIVE");
  });

  it("stays ACTIVE for a few seconds after the pointer leaves", () => {
    const g = new TierGovernor(0);
    g.update(10_000, busy);
    expect(g.update(10_000 + CALM_TO_IDLE_MS - 1, calm)).toBe("ACTIVE");
    expect(g.update(10_000 + CALM_TO_IDLE_MS, calm)).toBe("IDLE");
  });

  it("suspends when hidden, regardless of engagement", () => {
    const g = new TierGovernor(0);
    expect(g.update(5, { hidden: true, engaged: true })).toBe("SUSPENDED");
    expect(g.update(6, calm)).toBe("ACTIVE");
  });
});
