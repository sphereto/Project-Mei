import { describe, expect, it } from "vitest";
import { earlierLines, fadedReason, memoryNote, splitFacts, type FactView, type MemoryView } from "./memoryview";

const fact = (over: Partial<FactView>): FactView => ({
  id: 1,
  kind: "name",
  sentence: "Your name is Sam.",
  archived: false,
  superseded: false,
  firstMs: 0,
  ...over,
});

const view = (over: Partial<MemoryView> = {}): MemoryView => ({
  enabled: true,
  saved: true,
  facts: [],
  recent: [],
  turnCount: 0,
  locked: false,
  protected: true,
  recoveryKey: null,
  problem: null,
  ...over,
});

describe("splitFacts", () => {
  it("separates what she uses from what has faded", () => {
    const v = view({ facts: [fact({ id: 1 }), fact({ id: 2, archived: true }), fact({ id: 3, archived: true, superseded: true })] });
    const { active, faded } = splitFacts(v);
    expect(active.map((f) => f.id)).toEqual([1]);
    expect(faded.map((f) => f.id)).toEqual([2, 3]);
    expect(fadedReason(faded[0]!)).toBe("faded with time");
    expect(fadedReason(faded[1]!)).toBe("replaced by something newer");
  });
});

describe("memoryNote", () => {
  it("says what is kept and where, including how well it is protected", () => {
    expect(memoryNote(view({ turnCount: 3 }))).toBe("3 exchanges kept, encrypted in a file on this computer.");
    expect(memoryNote(view({ turnCount: 3, protected: false }))).toContain("unprotected");
    expect(memoryNote(view({ turnCount: 1, saved: false }))).toBe(
      "1 exchange kept, only until she quits (this run does not save).",
    );
    expect(memoryNote(view({ enabled: false }))).toContain("Off:");
    expect(memoryNote(view({ locked: true }))).toContain("could not be opened");
  });
});

describe("earlierLines", () => {
  it("lays turns out as you / her lines in order and skips empty ones", () => {
    const v = view({
      recent: [
        { atMs: 1, user: "hi", her: "hello" },
        { atMs: 2, user: "my name is Sam", her: "  " },
      ],
    });
    expect(earlierLines(v)).toEqual([
      { from: "you", text: "hi" },
      { from: "her", text: "hello" },
      { from: "you", text: "my name is Sam" },
    ]);
  });
});
