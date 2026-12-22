import { describe, expect, it } from "vitest";
import { DoubleClick } from "./click";

describe("DoubleClick", () => {
  it("is two quick clicks in the same place", () => {
    const clicks = new DoubleClick();
    expect(clicks.click(1000, 10, 10)).toBe(false);
    expect(clicks.click(1300, 14, 12)).toBe(true);
    expect(clicks.click(1400, 14, 12)).toBe(false); // a third click starts over
  });

  it("is not two slow clicks, two distant ones, or clicks around a drag", () => {
    const clicks = new DoubleClick();
    clicks.click(0, 0, 0);
    expect(clicks.click(500, 0, 0)).toBe(false);
    expect(clicks.click(600, 100, 0)).toBe(false);
    clicks.reset();
    expect(clicks.click(700, 100, 0)).toBe(false);
  });
});
