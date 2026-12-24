import { describe, expect, it } from "vitest";
import { HoldToTalk } from "./talk";

function setUp(start: () => Promise<unknown>) {
  const seen: string[] = [];
  const talk = new HoldToTalk({
    start,
    stop: async () => {
      seen.push("stop");
      return "hello";
    },
    heard: (text) => seen.push(text),
    failed: (error) => seen.push(`failed: ${error}`),
  });
  return { talk, seen };
}

describe("HoldToTalk", () => {
  it("waits for the start before stopping", async () => {
    let finish = (): void => {};
    const { talk, seen } = setUp(() => new Promise<void>((resolve) => (finish = resolve)));
    talk.press();
    const released = talk.release();
    expect(seen).toEqual([]);
    finish();
    await released;
    expect(seen).toEqual(["stop", "hello"]);
  });

  it("does not stop what never started", async () => {
    const { talk, seen } = setUp(() => Promise.reject("no microphone"));
    talk.press();
    await talk.release();
    expect(seen).toEqual(["failed: no microphone"]);
  });
});
