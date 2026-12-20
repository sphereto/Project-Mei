// Spotting a pat: the pointer rubbing back and forth over her head with no button pressed.
//
// A pointer that merely passes over her head must not count, or every trip across the screen would be a pat. So a
// pat needs both some distance travelled and some changes of direction inside a short window.

interface Sample {
  t: number;
  step: number;
  dir: -1 | 0 | 1;
}

export interface PatOptions {
  /** Path length needed within the window, in pixels. */
  pathPx: number;
  /** How many changes of horizontal direction are needed. */
  reversals: number;
  windowMs: number;
  /** After a pat, how long before the next one can count. */
  cooldownMs: number;
}

export const PAT_DEFAULTS: PatOptions = { pathPx: 140, reversals: 2, windowMs: 1500, cooldownMs: 1500 };

/** Horizontal moves smaller than this are jitter, not a direction. */
const MIN_DIRECTION_PX = 2;

export class PatDetector {
  private samples: Sample[] = [];
  private last: { x: number; y: number } | null = null;
  private lastPatMs = -Infinity;

  constructor(private readonly options: PatOptions = PAT_DEFAULTS) {}

  /**
   * Feed it the pointer every frame. `overHead` is whether it is on her head right now, and `enabled` whether she
   * can be patted at all (not held, not falling, not hiding). Returns true on the frame a pat is recognised.
   */
  update(nowMs: number, cursor: { x: number; y: number } | null, overHead: boolean, enabled: boolean): boolean {
    if (!cursor || !overHead || !enabled) {
      this.samples = [];
      this.last = null;
      return false;
    }
    if (this.last) {
      const dx = cursor.x - this.last.x;
      const step = Math.hypot(dx, cursor.y - this.last.y);
      if (step > 0) {
        const dir = Math.abs(dx) < MIN_DIRECTION_PX ? 0 : dx > 0 ? 1 : -1;
        this.samples.push({ t: nowMs, step, dir });
      }
    }
    this.last = { x: cursor.x, y: cursor.y };
    this.samples = this.samples.filter((s) => nowMs - s.t <= this.options.windowMs);

    const path = this.samples.reduce((sum, s) => sum + s.step, 0);
    let reversals = 0;
    let previous: -1 | 0 | 1 = 0;
    for (const s of this.samples) {
      if (s.dir === 0) continue;
      if (previous !== 0 && s.dir !== previous) reversals++;
      previous = s.dir;
    }
    if (path >= this.options.pathPx && reversals >= this.options.reversals && nowMs - this.lastPatMs >= this.options.cooldownMs) {
      this.lastPatMs = nowMs;
      this.samples = [];
      return true;
    }
    return false;
  }
}
