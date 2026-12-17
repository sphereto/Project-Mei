import { describe, expect, it } from "vitest";
import { capsulesFromSegments, shapesChanged, type Shape } from "./hitmap";

describe("capsulesFromSegments", () => {
  it("maps each segment to a capsule in the shape overlay-core expects", () => {
    const shapes = capsulesFromSegments([{ a: { x: 1, y: 2 }, b: { x: 3, y: 4 }, r: 5 }]);
    expect(shapes).toEqual([{ kind: "capsule", ax: 1, ay: 2, bx: 3, by: 4, r: 5 }]);
    // The Rust side deserializes {"kind":"capsule","ax":..}; check the exact wire format.
    expect(JSON.parse(JSON.stringify(shapes))[0].kind).toBe("capsule");
  });
});

describe("shapesChanged", () => {
  const a: Shape[] = [{ kind: "circle", x: 10, y: 10, r: 5 }];

  it("reports a change when there was nothing before", () => {
    expect(shapesChanged(null, a)).toBe(true);
  });

  it("ignores sub-pixel movement", () => {
    expect(shapesChanged(a, [{ kind: "circle", x: 10.5, y: 10, r: 5 }])).toBe(false);
  });

  it("notices real movement, resizing, and different counts or kinds", () => {
    expect(shapesChanged(a, [{ kind: "circle", x: 12, y: 10, r: 5 }])).toBe(true);
    expect(shapesChanged(a, [{ kind: "circle", x: 10, y: 10, r: 8 }])).toBe(true);
    expect(shapesChanged(a, [...a, ...a])).toBe(true);
    expect(shapesChanged(a, [{ kind: "rect", x: 10, y: 10, w: 5, h: 5 }])).toBe(true);
  });
});
