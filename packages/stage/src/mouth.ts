// How far her mouth is open while she speaks. The native side sends one loudness level (0 to 100) per slice.

/** The widest the mouth opens: fully open looks like shouting. */
const WIDEST = 0.7;

export class Mouth {
  private levels: number[] = [];
  private frameMs = 40;
  private startedAt = 0;

  /** Starts a new timeline; an empty one shuts the mouth. */
  start(frameMs: number, levels: number[], now: number): void {
    this.frameMs = frameMs;
    this.levels = levels;
    this.startedAt = now;
  }

  speaking(now: number): boolean {
    return (now - this.startedAt) / this.frameMs < this.levels.length;
  }

  /** 0 (shut) to 1, blended between slices so it does not flicker. */
  open(now: number): number {
    if (!this.speaking(now)) return 0;
    const at = Math.max(0, (now - this.startedAt) / this.frameMs);
    const i = Math.floor(at);
    const from = this.levels[i] ?? 0;
    const to = this.levels[i + 1] ?? 0;
    return ((from + (to - from) * (at - i)) / 100) * WIDEST;
  }
}
