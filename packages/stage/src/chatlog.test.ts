import { describe, expect, it } from "vitest";
import { MAX_LINES, Transcript } from "./chatlog";

describe("Transcript", () => {
  it("keeps lines in order and trims them", () => {
    const t = new Transcript();
    t.add("you", "  hello ");
    t.add("her", "Hi!");
    expect(t.lines).toEqual([
      { from: "you", text: "hello" },
      { from: "her", text: "Hi!" },
    ]);
  });

  it("ignores empty lines", () => {
    const t = new Transcript();
    expect(t.add("you", "   ")).toBeNull();
    expect(t.lines).toHaveLength(0);
  });

  it("forgets the oldest lines past the limit", () => {
    const t = new Transcript();
    for (let i = 0; i < MAX_LINES + 5; i++) t.add("you", `line ${i}`);
    expect(t.lines).toHaveLength(MAX_LINES);
    expect(t.lines[0]?.text).toBe("line 5");
  });
});

import { describeAi, type AiView } from "./chatlog";

const status = (over: Partial<NonNullable<AiView["status"]>>): AiView => ({
  enabled: true,
  provider: "mock",
  status: { spentUsd: 0, capUsd: 5, todayUsd: 0, dailyLimitUsd: 1, percent: 0, level: "ok", ...over },
});

describe("describeAi", () => {
  it("says so when no AI is connected", () => {
    expect(describeAi({ enabled: false, provider: "", status: null })).toEqual({
      text: "No AI connected. She answers in her own words.",
      level: "off",
    });
  });

  it("shows the meter, with small amounts visible", () => {
    expect(describeAi(status({})).text).toBe("AI: mock · $0.00 of $5.00 this month");
    expect(describeAi(status({ spentUsd: 0.0012 })).text).toContain("$0.0012 of $5.00");
    expect(describeAi(status({ spentUsd: 2.5, level: "warn" })).level).toBe("warn");
  });

  it("explains a stop and a daily pause", () => {
    const stopped = describeAi(status({ spentUsd: 5, level: "stopped" }));
    expect(stopped.level).toBe("stopped");
    expect(stopped.text).toContain("own words");
    const paused = describeAi(status({ todayUsd: 1, level: "paused" }));
    expect(paused.level).toBe("paused");
    expect(paused.text).toContain("until tomorrow");
  });
});
