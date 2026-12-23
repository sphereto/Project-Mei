// How she shows a reaction: a facial expression, a head movement and a little bounce, shaped over time.
//
// The engine only says which kind of reaction ("huff", "happy"...) and for how long. Everything about how it looks
// lives here, as a pure function of the kind and the time, so it can be tested without drawing anything. Real
// animation clips replace the head and body movement later (Slice 4); the kinds stay the same.

/** The expressions every VRM model has (VRM 1.0 preset names). */
export type Expression = "happy" | "angry" | "surprised" | "relaxed" | "sad";

export const EXPRESSIONS: readonly Expression[] = ["happy", "angry", "surprised", "relaxed", "sad"];

export interface Emote {
  /** Which expression to show, or null for a plain face. */
  expression: Expression | null;
  /** How strongly, 0 to 1. */
  weight: number;
  /** Extra head turn and nod, in radians (pitch positive = chin down). */
  headYaw: number;
  headPitch: number;
  /** A small hop, in meters. */
  bob: number;
  /** How far one hand is raised to wave, 0 to 1, and where the hand is in its swing (-1 to 1). */
  wave: number;
  swing: number;
}

export const NEUTRAL: Emote = { expression: null, weight: 0, headYaw: 0, headPitch: 0, bob: 0, wave: 0, swing: 0 };

/** 0 to 1 and back to 0: eases in over `attack`, holds, eases out over `release` (all in seconds). */
export function envelope(elapsedS: number, durationS: number, attack: number, release: number): number {
  if (elapsedS <= 0 || elapsedS >= durationS) return 0;
  const inn = Math.min(1, elapsedS / attack);
  const out = Math.min(1, (durationS - elapsedS) / release);
  const t = Math.min(inn, out);
  return t * t * (3 - 2 * t); // smoothstep, so the start and the end are gentle
}

interface Recipe {
  expression: Expression;
  weight: number;
  /** Head shake: amplitude (radians) and speed (radians per second). */
  shake?: [number, number];
  /** Head droop or lift, held for the whole reaction (radians, chin down positive). */
  pitch?: number;
  /** A nod: amplitude and speed. */
  nod?: [number, number];
  /** A hop: height in meters and speed. */
  hop?: [number, number];
  /** Slow side-to-side sway (radians). */
  sway?: number;
  /** Raises a hand and waves it. */
  wave?: boolean;
}

const RECIPES: Record<string, Recipe> = {
  notice: { expression: "surprised", weight: 0.6, pitch: -0.12 },
  huff: { expression: "angry", weight: 0.55, shake: [0.28, 16] },
  annoyed: { expression: "angry", weight: 0.95, shake: [0.2, 12], pitch: 0.16 },
  upset: { expression: "sad", weight: 0.9, pitch: 0.2 },
  happy: { expression: "happy", weight: 1, nod: [0.07, 7], hop: [0.012, 9] },
  groggy: { expression: "relaxed", weight: 0.6, pitch: 0.28, sway: 0.12 },
  // She turns to you while she answers: a soft smile and a small attentive nod.
  talk: { expression: "relaxed", weight: 0.45, nod: [0.05, 5], pitch: -0.03 },
  // After a fall: a start and a little hop, or woozy and swaying.
  // Something is due: she waves to catch your eye.
  alert: { expression: "happy", weight: 0.8, hop: [0.015, 8], wave: true },
  startled: { expression: "surprised", weight: 0.9, pitch: -0.1, hop: [0.02, 10] },
  dizzy: { expression: "sad", weight: 0.5, pitch: 0.2, sway: 0.25, shake: [0.1, 5] },
};

/** The look at `elapsedMs` into a reaction of `kind` that lasts `durationMs`. Unknown kinds are a plain face. */
export function emoteFor(kind: string, elapsedMs: number, durationMs: number): Emote {
  const recipe = RECIPES[kind];
  if (!recipe) return NEUTRAL;
  const t = elapsedMs / 1000;
  const total = durationMs / 1000;
  const e = envelope(t, total, 0.15, Math.min(0.5, total / 2));
  const shake = recipe.shake ? Math.sin(t * recipe.shake[1]) * recipe.shake[0] : 0;
  const nod = recipe.nod ? Math.sin(t * recipe.nod[1]) * recipe.nod[0] : 0;
  const sway = recipe.sway ? Math.sin(t * 2.2) * recipe.sway : 0;
  const hop = recipe.hop ? Math.abs(Math.sin(t * recipe.hop[1])) * recipe.hop[0] : 0;
  return {
    expression: recipe.expression,
    weight: recipe.weight * e,
    headYaw: (shake + sway) * e,
    headPitch: ((recipe.pitch ?? 0) + nod) * e,
    bob: hop * e,
    wave: recipe.wave ? envelope(t, total, 0.4, Math.min(0.6, total / 2)) : 0,
    swing: recipe.wave ? Math.sin(t * 9) : 0,
  };
}

/** Every kind the renderer knows how to show (the tests check the shipped profile uses only these). */
export const KNOWN_KINDS: readonly string[] = Object.keys(RECIPES);
