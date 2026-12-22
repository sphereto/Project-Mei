import { describe, expect, it } from "vitest";
import { placeBubble, subtitleAlpha, wrapText } from "./subtitle";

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

describe("placeBubble", () => {
  const stage = { width: 1000, height: 600 };
  const box = { width: 200, height: 60 };
  const options = { gap: 50, margin: 12 };

  it("sits beside her head, on the side with more room", () => {
    expect(placeBubble({ x: 300, y: 300 }, box, stage, options)).toEqual({ x: 350, y: 261, side: "right" });
    expect(placeBubble({ x: 700, y: 300 }, box, stage, options)).toEqual({ x: 450, y: 261, side: "left" });
  });

  it("keeps its side while that still fits, and moves across when it no longer does", () => {
    expect(placeBubble({ x: 600, y: 300 }, box, stage, options, "right").side).toBe("right");
    expect(placeBubble({ x: 900, y: 300 }, box, stage, options, "right").side).toBe("left");
  });

  it("goes above her on a Stage too narrow for either side", () => {
    const narrow = { width: 300, height: 600 };
    expect(placeBubble({ x: 150, y: 300 }, box, narrow, options)).toEqual({ x: 50, y: 190, side: "above" });
  });

  it("stays inside the Stage", () => {
    expect(placeBubble({ x: 300, y: 10 }, box, stage, options).y).toBe(12);
    expect(placeBubble({ x: 300, y: 599 }, box, stage, options).y).toBeLessThanOrEqual(600 - 12 - 60);
  });
});
