// What she does while nothing is happening: a slow sway all the time, and now and then a small gesture.
//
// Each gesture has a slot name ("idle.stretch" and so on). The movements here are made in code; an animation clip
// for a slot replaces that code later, and the timing below stays. No three.js here, so it is easy to test.

export type IdleSlot = "idle.look_around" | "idle.shift_weight" | "idle.stretch" | "idle.tilt_head";

/** Offsets added on top of her standing pose. Angles in radians, lengths in meters. */
export interface IdlePose {
  headYaw: number;
  /** Positive is chin down. */
  headPitch: number;
  /** Head tilted toward a shoulder. */
  headRoll: number;
  /** Hips moved sideways (the legs lean the other way, so her feet stay put). */
  hipsShift: number;
  spineRoll: number;
  /** How far the arms are lifted out from her sides. */
  armRaise: number;
  /** Positive leans forward. */
  chestPitch: number;
  /** 0 open to 1 closed. */
  eyesClosed: number;
  /** A soft smile, 0 to 1. */
  smile: number;
  /** 0: she watches the pointer as usual. 1: the gesture has her head, and the pointer is ignored. */
  attention: number;
}

export const STILL: IdlePose = {
  headYaw: 0,
  headPitch: 0,
  headRoll: 0,
  hipsShift: 0,
  spineRoll: 0,
  armRaise: 0,
  chestPitch: 0,
  eyesClosed: 0,
  smile: 0,
  attention: 0,
};

export const IDLE_SECONDS: Record<IdleSlot, number> = {
  "idle.look_around": 4.5,
  "idle.shift_weight": 6,
  "idle.stretch": 4,
  "idle.tilt_head": 3,
};

const smooth = (t: number): number => {
  const c = Math.min(1, Math.max(0, t));
  return c * c * (3 - 2 * c);
};

/** Eases in over `attack` seconds, holds, and eases out over `release` seconds. */
const swell = (t: number, total: number, attack: number, release: number): number =>
  Math.min(smooth(t / attack), smooth((total - t) / release));

/** The pose `t` seconds into a gesture. `side` is 1 or -1, so it does not always go the same way. */
export function gesturePose(slot: IdleSlot, t: number, side: number): IdlePose {
  const total = IDLE_SECONDS[slot];
  if (t <= 0 || t >= total) return STILL;
  switch (slot) {
    case "idle.look_around": {
      // One way, hold, across to the other, hold, back.
      const turn = smooth(t / 0.8) - 2 * smooth((t - 1.8) / 1) + smooth((t - 3.6) / 0.8);
      return { ...STILL, headYaw: 0.6 * side * turn, headPitch: -0.05 * swell(t, total, 0.8, 0.8), attention: swell(t, total, 0.5, 0.7) };
    }
    case "idle.shift_weight": {
      const e = swell(t, total, 1.4, 1.6);
      return { ...STILL, hipsShift: 0.04 * side * e, spineRoll: 0.05 * side * e, headRoll: -0.05 * side * e };
    }
    case "idle.stretch": {
      const e = swell(t, total, 1.3, 1.2);
      return { ...STILL, armRaise: 2.4 * e, chestPitch: -0.12 * e, headPitch: -0.18 * e, eyesClosed: smooth((e - 0.5) * 2), attention: e };
    }
    case "idle.tilt_head": {
      const e = swell(t, total, 0.6, 0.8);
      return { ...STILL, headRoll: 0.3 * side * e, smile: 0.5 * e };
    }
  }
}

/** The sway that never stops while she stands, so she is never a statue. */
export function swayPose(time: number): IdlePose {
  const slow = Math.sin((time * Math.PI * 2) / 9);
  return { ...STILL, hipsShift: 0.008 * slow, spineRoll: 0.012 * slow, headRoll: 0.015 * Math.sin((time * Math.PI * 2) / 13) };
}

function mix(a: IdlePose, b: IdlePose, amount: number): IdlePose {
  const out = { ...a };
  for (const key of Object.keys(out) as (keyof IdlePose)[]) out[key] = a[key] + b[key] * amount;
  return out;
}

/** Seconds of quiet before the first gesture, and between gestures: a shortest wait plus a random extra. */
const FIRST_WAIT = [4, 4] as const;
const NEXT_WAIT = [8, 10] as const;
/** How fast everything fades when something else needs her body (per second). */
const FADE_PER_S = 4;

export interface IdleSignals {
  /** She is standing with nothing else going on. */
  free: boolean;
  /** The pointer is near her: she should watch it rather than look around. */
  engaged: boolean;
}

/** Decides when to make which gesture. Feed it every frame. */
export class IdleDirector {
  private playing: { slot: IdleSlot; t: number; side: number; cancelled: boolean } | null = null;
  private wait: number;
  private last: IdleSlot | null = null;
  /** 0 to 1: how much of the idle movement shows. Eases to 0 when she is busy. */
  private gate = 0;
  private gestureGate = 1;
  private time = 0;
  /** Gestures that have an animation clip, and how long each clip lasts. */
  private readonly clips = new Map<IdleSlot, number>();

  constructor(private readonly random: () => number = Math.random) {
    this.wait = FIRST_WAIT[0] + random() * FIRST_WAIT[1];
  }

  /** The gesture going on, if any. */
  get current(): IdleSlot | null {
    return this.playing?.slot ?? null;
  }

  /** The gesture going on and how far into it she is, in seconds. */
  get gesture(): { slot: IdleSlot; time: number } | null {
    return this.playing ? { slot: this.playing.slot, time: this.playing.t } : null;
  }

  /** A clip fills this gesture's slot (or, with null, no longer does): it sets the length and does the moving. */
  setClipSeconds(slot: IdleSlot, seconds: number | null): void {
    if (seconds === null) this.clips.delete(slot);
    else this.clips.set(slot, seconds);
  }

  update(dt: number, signals: IdleSignals): IdlePose {
    this.time += dt;
    this.gate = Math.min(1, Math.max(0, this.gate + (signals.free ? 1 : -1) * FADE_PER_S * dt));

    const playing = this.playing;
    if (playing) {
      playing.t += dt;
      // Once interrupted it does not come back, even if the interruption was short.
      if (!signals.free || (signals.engaged && playing.slot === "idle.look_around")) playing.cancelled = true;
      if (playing.cancelled) this.gestureGate = Math.max(0, this.gestureGate - FADE_PER_S * dt);
      if (playing.t >= (this.clips.get(playing.slot) ?? IDLE_SECONDS[playing.slot]) || this.gestureGate === 0) {
        this.playing = null;
        this.wait = NEXT_WAIT[0] + this.random() * NEXT_WAIT[1];
      }
    } else if (signals.free) {
      this.wait -= dt;
      if (this.wait <= 0) this.start(signals.engaged);
    }

    const sway = mix(STILL, swayPose(this.time), this.gate);
    const now = this.playing;
    return now && !this.clips.has(now.slot) ? mix(sway, gesturePose(now.slot, now.t, now.side), this.gestureGate) : sway;
  }

  private start(engaged: boolean): void {
    const choices = (Object.keys(IDLE_SECONDS) as IdleSlot[]).filter(
      (slot) => slot !== this.last && !(engaged && slot === "idle.look_around"),
    );
    const slot = choices[Math.min(choices.length - 1, Math.floor(this.random() * choices.length))]!;
    this.last = slot;
    this.gestureGate = 1;
    this.playing = { slot, t: 0, side: this.random() < 0.5 ? -1 : 1, cancelled: false };
  }
}
