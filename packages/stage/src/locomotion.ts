// Where she is and whether she is walking, worked out from the engine's directives.
//
// The engine does not stream positions. It says "walk from A to B at this speed, starting at this engine time" and
// the Stage works out where she is on every frame. That keeps working when frames are slow, when the Stage starts
// in the middle of a walk, or when a message arrives late.

export interface Floor {
  minX: number;
  maxX: number;
}

export type Directive =
  | { type: "goTo"; fromX: number; toX: number; speedPxPerS: number; startMs: number }
  | { type: "stand"; x: number };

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
}

export interface Pose {
  /** Position along the floor, in Stage pixels. */
  x: number;
  walking: boolean;
  /** -1 walking left, 1 walking right, 0 standing. */
  direction: -1 | 0 | 1;
}

/** Position, and whether she is still walking, at an engine time. */
export function poseAt(directive: Directive, engineMs: number): Pose {
  if (directive.type === "stand") return { x: directive.x, walking: false, direction: 0 };
  const { fromX, toX, speedPxPerS, startMs } = directive;
  const total = Math.abs(toX - fromX);
  const sign = Math.sign(toX - fromX);
  const travelled = Math.max(0, ((engineMs - startMs) / 1000) * speedPxPerS);
  if (travelled >= total || sign === 0) return { x: toX, walking: false, direction: 0 };
  return { x: fromX + sign * travelled, walking: true, direction: sign > 0 ? 1 : -1 };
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
export function floorFor(width: number, leftMarginPx: number, rightMarginPx: number): Floor {
  const maxX = Math.max(leftMarginPx, width - rightMarginPx);
  return { minX: Math.min(leftMarginPx, maxX), maxX };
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
