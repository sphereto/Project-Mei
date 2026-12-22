// Where she is and whether she is walking, worked out from the engine's directives.
//
// The engine does not stream positions. It says "walk from A to B at this speed, starting at this engine time" and
// the Stage works out where she is on every frame. That keeps working when frames are slow, when the Stage starts
// in the middle of a walk, or when a message arrives late.

export interface Floor {
  minX: number;
  maxX: number;
  /** Hidden: her centre sits this far beyond the end of the floor. */
  hideInset: number;
  /** Peeking: her centre sits this far beyond the end of the floor. */
  peekInset: number;
}

export type Side = "left" | "right";

export type Directive =
  | { type: "goTo"; fromX: number; toX: number; speedPxPerS: number; startMs: number }
  | { type: "stand"; x: number }
  /** Where the user left her; above the floor when `y` > 0. */
  | { type: "float"; fromX: number; x: number; y: number; startMs: number }
  | { type: "held"; x: number }
  | { type: "fall"; x: number; fromY: number; toY: number; gravityPxPerS2: number; startMs: number }
  | { type: "perch"; windowId: number; relX: number; x: number; y: number }
  | { type: "hide"; side: Side; hiddenX: number; peekX: number; peeking: boolean; y?: number }
  | { type: "settle"; x: number; pose: SettlePose }
  | { type: "react"; x: number; kind: string; startMs: number; durationMs: number; y?: number };

/** Sitting down on the floor to rest, or curled up asleep. */
export type SettlePose = "sit" | "sleep";

/**
 * The top edge of a window as a place to sit. `y` is the height of the edge above the floor line (Stage pixels);
 * `visible` lists the stretches of the edge that no other window covers.
 */
export interface Perch {
  id: number;
  left: number;
  right: number;
  y: number;
  visible: [number, number][];
}

/** What the Stage tells the engine about the user's hands on her. */
export type BodyEvent =
  | { type: "grab"; x: number }
  | { type: "drop"; x: number; y: number }
  | { type: "poke" }
  | { type: "pat" }
  | { type: "pointerNear"; near: boolean };

/** What the engine sends when a Stage attaches. */
export interface BodyView {
  nowMs: number;
  activity: string;
  floor: Floor;
  directive: Directive;
}

/** What the engine sends whenever she starts a new activity. */
export interface EngineEvent {
  atMs: number;
  activity: string;
  directive: Directive;
  /** A line she says as she does it, shown as a subtitle. */
  say?: { text: string; durationMs: number };
}

export interface Pose {
  /** Position along the floor, in Stage pixels. */
  x: number;
  /** Height of her feet above the floor, in Stage pixels. */
  y: number;
  walking: boolean;
  /** -1 walking left, 1 walking right, 0 standing. While hiding: the way she faces (toward the screen). */
  direction: -1 | 0 | 1;
  /** `free`: on the floor; `held`: the user has her (the Stage places her); `falling`; `hidden`: at the screen edge. */
  mode: "free" | "held" | "falling" | "hidden" | "perched";
  /** While perched: which window, and how far from its left edge she sits. */
  perch: { windowId: number; relX: number } | null;
  /** Hidden and sliding out to look at the pointer. */
  peeking: boolean;
  /** Resting on the floor (sitting, or asleep), or null when on her feet. */
  settle: SettlePose | null;
  /** A reaction in progress: what kind, and how far through it she is. */
  react: { kind: string; elapsedMs: number; durationMs: number } | null;
}

/** The little drop and spring-back after she is let go: how deep, how long one swing, how fast it dies. */
const SETTLE_DIP_PX = 34;
const SETTLE_SWING_S = 0.5;
const SETTLE_FADE_S = 0.25;
const SETTLE_END_S = 1.3;
/** Coming out of hiding takes this long. */
const GLIDE_S = 0.5;

/** Height offset (negative is down) this many seconds after being let go. It starts and ends at zero. */
export function settleOffset(seconds: number): number {
  if (seconds <= 0 || seconds >= SETTLE_END_S) return 0;
  return -SETTLE_DIP_PX * Math.exp(-seconds / SETTLE_FADE_S) * Math.sin((2 * Math.PI * seconds) / SETTLE_SWING_S);
}

/** Position, and whether she is still walking, at an engine time. */
export function poseAt(directive: Directive, engineMs: number): Pose {
  const base = {
    y: 0,
    walking: false,
    direction: 0 as const,
    mode: "free" as const,
    peeking: false,
    perch: null,
    settle: null as SettlePose | null,
    react: null as Pose["react"],
  };
  if (directive.type === "stand") return { ...base, x: directive.x };
  if (directive.type === "float") {
    const t = Math.max(0, (engineMs - directive.startMs) / 1000);
    const k = Math.min(1, t / GLIDE_S);
    const x = directive.fromX + (directive.x - directive.fromX) * k * k * (3 - 2 * k);
    // On the floor there is nowhere to dip to.
    const y = directive.y > 0 ? Math.max(0, directive.y + settleOffset(t)) : 0;
    return { ...base, x, y };
  }
  if (directive.type === "held") return { ...base, x: directive.x, mode: "held" };
  if (directive.type === "settle") return { ...base, x: directive.x, settle: directive.pose };
  if (directive.type === "react") {
    const elapsedMs = Math.max(0, engineMs - directive.startMs);
    return { ...base, x: directive.x, y: directive.y ?? 0, react: { kind: directive.kind, elapsedMs, durationMs: directive.durationMs } };
  }
  if (directive.type === "fall") {
    const t = Math.max(0, (engineMs - directive.startMs) / 1000);
    const y = Math.max(directive.toY, directive.fromY - 0.5 * directive.gravityPxPerS2 * t * t);
    return { ...base, x: directive.x, y, mode: y > directive.toY ? "falling" : "free" };
  }
  if (directive.type === "perch") {
    return {
      ...base,
      x: directive.x,
      y: directive.y,
      mode: "perched",
      perch: { windowId: directive.windowId, relX: directive.relX },
    };
  }
  if (directive.type === "hide") {
    return {
      ...base,
      x: directive.peeking ? directive.peekX : directive.hiddenX,
      y: directive.y ?? 0,
      direction: directive.side === "left" ? 1 : -1,
      mode: "hidden",
      peeking: directive.peeking,
    };
  }
  const { fromX, toX, speedPxPerS, startMs } = directive;
  const total = Math.abs(toX - fromX);
  const sign = Math.sign(toX - fromX);
  const travelled = Math.max(0, ((engineMs - startMs) / 1000) * speedPxPerS);
  if (travelled >= total || sign === 0) return { ...base, x: toX };
  return { ...base, x: fromX + sign * travelled, walking: true, direction: sign > 0 ? 1 : -1 };
}

/**
 * The Stage's copy of the engine's clock and her current directive.
 *
 * Engine time is milliseconds since the engine started. The Stage learns it once, when it attaches, and then
 * counts forward with its own clock. Directives older than the one in force are ignored, which covers events that
 * were already in flight when the Stage attached.
 */
export class BodyClock {
  private directive: Directive | null = null;
  private directiveAtMs = -Infinity;
  private offsetMs = 0;

  get attached(): boolean {
    return this.directive !== null;
  }

  /** `localNowMs` is the Stage's own clock (performance.now()) at the moment the view arrived. */
  attach(view: BodyView, localNowMs: number): void {
    this.offsetMs = view.nowMs - localNowMs;
    this.directive = view.directive;
    // Anything the engine did before `nowMs` is already reflected in `view.directive`.
    this.directiveAtMs = view.nowMs;
  }

  apply(event: EngineEvent): void {
    if (!this.directive || event.atMs < this.directiveAtMs) return;
    this.directive = event.directive;
    this.directiveAtMs = event.atMs;
  }

  engineNow(localNowMs: number): number {
    return localNowMs + this.offsetMs;
  }

  pose(localNowMs: number): Pose | null {
    return this.directive ? poseAt(this.directive, this.engineNow(localNowMs)) : null;
  }
}

/** The floor a Stage of this width offers: from a left margin to where she used to stand on the right. */
export function floorFor(
  width: number,
  leftMarginPx: number,
  rightMarginPx: number,
  hideInset = 0,
  peekInset = 0,
): Floor {
  const maxX = Math.max(leftMarginPx, width - rightMarginPx);
  return { minX: Math.min(leftMarginPx, maxX), maxX, hideInset, peekInset };
}

/**
 * How far past the end of the floor her centre goes to hide or peek, so that `sliverPx` (hidden) or `peekPx`
 * (peeking) of her body stays on screen. The floor margin is the distance from the screen edge to the end of the floor.
 */
export function edgeInsets(marginPx: number, halfBodyPx: number, sliverPx: number, peekPx: number) {
  return { hideInset: marginPx + halfBodyPx - sliverPx, peekInset: marginPx + halfBodyPx - peekPx };
}

/** One full walk cycle (left step plus right step) covers this many meters. */
export const STRIDE_M = 1.1;

/**
 * Walk cycle phase in radians for a distance walked. Tying the phase to distance (not to time) means the feet do
 * not slide: faster walking means faster steps automatically.
 */
export function walkPhase(distanceM: number): number {
  return (distanceM / STRIDE_M) * Math.PI * 2;
}
