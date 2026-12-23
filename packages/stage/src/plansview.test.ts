import { describe, expect, it } from "vitest";
import { dueSoon, plansWhen } from "./plansview";

const at = (day: number, h: number, m = 0) => new Date(2026, 11, day, h, m).getTime();

describe("the Plans panel", () => {
  it("says when in everyday words", () => {
    const now = at(23, 15);
    expect(plansWhen(at(23, 17), now)).toBe("Today 5:00 PM");
    expect(plansWhen(at(24, 9), now, "daily")).toBe("Tomorrow 9:00 AM · every day");
    expect(plansWhen(at(22, 9), now)).toBe("Yesterday 9:00 AM");
    expect(plansWhen(at(30, 14), now)).toMatch(/^Wed.*30 Dec.* 2:00 PM$/);
  });

  it("starts the time box on a round five minutes, rolling into the next day", () => {
    expect(dueSoon(new Date(2026, 11, 23, 15, 2))).toBe("2026-12-23T15:15");
    expect(dueSoon(new Date(2026, 11, 23, 23, 49))).toBe("2026-12-24T00:00");
  });
});
