// Animation clips (.vrma files), by slot: which one should be playing now, and how to fade between them.
//
// A slot with no file keeps the movement made in code. No three.js here, so it is easy to test.

/** The slots a clip can fill. The native side has the same list. */
export const CLIP_SLOTS = [
  "idle.stand",
  "idle.look_around",
  "idle.shift_weight",
  "idle.stretch",
  "idle.tilt_head",
  "reaction.pat",
  "reaction.poke",
  "reaction.alert",
  "sit.edge",
  "held.dangle",
] as const;

export type ClipSlot = (typeof CLIP_SLOTS)[number];

/** These repeat for as long as they are wanted; the others play once. */
export const LOOPING: ReadonlySet<ClipSlot> = new Set<ClipSlot>(["idle.stand", "sit.edge", "held.dangle"]);

/** A clip that should be showing. `time` is how far into a play-once clip she is; loops keep their own time. */
export interface Wanted {
  slot: ClipSlot;
  time: number;
}

/** One clip to draw this frame, with how much of it shows. */
export interface ClipLayer {
  slot: ClipSlot;
  time: number;
  weight: number;
}

/** What she is doing, as far as choosing a clip goes. */
export interface Doing {
  held: boolean;
  perched: boolean;
  /** Walking, resting or hiding: none of those has a slot. */
  otherPose: boolean;
  react: { kind: string; elapsedMs: number } | null;
  gesture: { slot: ClipSlot; time: number } | null;
}

const REACTION_SLOTS: Record<string, ClipSlot> = {
  happy: "reaction.pat",
  notice: "reaction.poke",
  huff: "reaction.poke",
  annoyed: "reaction.poke",
  upset: "reaction.poke",
  alert: "reaction.alert",
};

/**
 * The clip for what she is doing, or null for the code movement. Something without a file of its own gets no clip at
 * all (not the standing loop), because a playing clip would cover the code movement for it.
 */
export function wantedClip(doing: Doing, has: (slot: ClipSlot) => boolean): Wanted | null {
  const pick = (slot: ClipSlot | undefined, time = 0): Wanted | null => (slot && has(slot) ? { slot, time } : null);
  if (doing.held) return pick("held.dangle");
  if (doing.perched) return pick("sit.edge");
  if (doing.otherPose) return null;
  if (doing.react) return pick(REACTION_SLOTS[doing.react.kind], doing.react.elapsedMs / 1000);
  if (doing.gesture) return pick(doing.gesture.slot, doing.gesture.time);
  return pick("idle.stand");
}

/** Seconds to fade a clip in or out. */
export const FADE_S = 0.25;

/** Cross-fades from one clip to the next, so she never snaps between poses. Feed it every frame. */
export class ClipBlender {
  private layers: (ClipLayer & { leaving: boolean })[] = [];

  update(dt: number, wanted: Wanted | null): ClipLayer[] {
    let current = this.layers.find((l) => !l.leaving);
    if (current && current.slot !== wanted?.slot) {
      current.leaving = true;
      current = undefined;
    }
    if (wanted && !current) {
      // Wanted again while still fading out: pick it up from where it was.
      current = this.layers.find((l) => l.slot === wanted.slot);
      if (current) current.leaving = false;
      else this.layers.push((current = { slot: wanted.slot, time: 0, weight: 0, leaving: false }));
    }
    for (const layer of this.layers) {
      layer.weight = Math.min(1, Math.max(0, layer.weight + ((layer.leaving ? -1 : 1) * dt) / FADE_S));
      // Loops and clips on their way out keep running; a play-once clip follows the time it is given.
      layer.time = layer === current && !LOOPING.has(layer.slot) ? wanted!.time : layer.time + dt;
    }
    this.layers = this.layers.filter((l) => !(l.leaving && l.weight === 0));
    // The newest is drawn last, on top.
    return [...this.layers].sort((a, b) => Number(!a.leaving) - Number(!b.leaving)).map(({ slot, time, weight }) => ({ slot, time, weight }));
  }
}
