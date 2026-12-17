// The hit-map: screen-space shapes that tell the native side where she is (same JSON as overlay-core's Shape).

export type Shape =
  | { kind: "circle"; x: number; y: number; r: number }
  | { kind: "capsule"; ax: number; ay: number; bx: number; by: number; r: number }
  | { kind: "rect"; x: number; y: number; w: number; h: number };

export interface Segment {
  a: { x: number; y: number };
  b: { x: number; y: number };
  r: number;
}

/** Turns projected body segments into capsules. */
export function capsulesFromSegments(segments: Segment[]): Shape[] {
  return segments.map((s) => ({
    kind: "capsule",
    ax: s.a.x,
    ay: s.a.y,
    bx: s.b.x,
    by: s.b.y,
    r: s.r,
  }));
}

/** True if the two lists differ by more than `tolerance` pixels anywhere (or in length or kind). */
export function shapesChanged(prev: Shape[] | null, next: Shape[], tolerance = 1): boolean {
  if (!prev || prev.length !== next.length) return true;
  for (let i = 0; i < next.length; i++) {
    const a = prev[i] as Shape;
    const b = next[i] as Shape;
    if (a.kind !== b.kind) return true;
    const av = Object.values(a).filter((v): v is number => typeof v === "number");
    const bv = Object.values(b).filter((v): v is number => typeof v === "number");
    if (av.some((v, j) => Math.abs(v - (bv[j] as number)) > tolerance)) return true;
  }
  return false;
}
