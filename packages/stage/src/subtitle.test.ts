import { describe, expect, it } from "vitest";
import { placeSubtitle, subtitleAlpha, wrapText } from "./subtitle";

// Every character is 10 px wide.
const measure = (s: string) => s.length * 10;

describe("wrapText", () => {
  it("keeps a short line whole", () => {
    expect(wrapText("Hello there", 300, measure)).toEqual(["Hello there"]);
  });

  it("breaks between words when the line gets too wide", () => {
    expect(wrapText("one two three four", 90, measure)).toEqual(["one two", "three", "four"]);
  });

  it("never splits a word, even a long one, and ignores extra spaces", () => {
    expect(wrapText("  extraordinarily   long ", 50, measure)).toEqual(["extraordinarily", "long"]);
    expect(wrapText("   ", 50, measure)).toEqual([]);
  });
});

describe("subtitleAlpha", () => {
  it("fades in, holds and fades out", () => {
    expect(subtitleAlpha(0, 3000)).toBe(0);
    expect(subtitleAlpha(75, 3000)).toBeCloseTo(0.5, 5);
    expect(subtitleAlpha(1500, 3000)).toBe(1);
    expect(subtitleAlpha(2775, 3000)).toBeCloseTo(0.5, 5);
    expect(subtitleAlpha(3000, 3000)).toBe(0);
    expect(subtitleAlpha(-5, 3000)).toBe(0);
  });

  it("copes with a very short subtitle", () => {
    for (const t of [0, 50, 100, 150, 199]) {
      const a = subtitleAlpha(t, 200);
      expect(a).toBeGreaterThanOrEqual(0);
      expect(a).toBeLessThanOrEqual(1);
    }
  });
});

describe("placeSubtitle", () => {
  const stage = { width: 1000, height: 600 };
  const box = { width: 200, height: 60 };
  const options = { gap: 70, margin: 12 };

  it("centers the box above her head", () => {
    expect(placeSubtitle({ x: 500, y: 300 }, box, stage, options)).toEqual({ x: 400, y: 170 });
  });

  it("goes below her head when there is no room above", () => {
    expect(placeSubtitle({ x: 500, y: 100 }, box, stage, options)).toEqual({ x: 400, y: 170 });
  });

  it("stays inside the Stage at both sides", () => {
    expect(placeSubtitle({ x: 20, y: 300 }, box, stage, options).x).toBe(12);
    expect(placeSubtitle({ x: 990, y: 300 }, box, stage, options).x).toBe(1000 - 12 - 200);
  });

  it("stays inside the Stage at the bottom too", () => {
    const placed = placeSubtitle({ x: 500, y: 10 }, box, stage, options);
    expect(placed.y + box.height).toBeLessThanOrEqual(stage.height - 12);
  });
});
