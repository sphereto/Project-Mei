// The memory browser's logic, apart from the page so it can be tested without a browser.

export interface FactView {
  id: number;
  kind: string;
  sentence: string;
  archived: boolean;
  superseded: boolean;
  firstMs: number;
}

export interface TurnView {
  atMs: number;
  user: string;
  her: string;
}

/** What the app reports (see `memory_get`). */
export interface MemoryView {
  enabled: boolean;
  saved: boolean;
  facts: FactView[];
  recent: TurnView[];
  turnCount: number;
  /** There is a saved memory that could not be opened. */
  locked: boolean;
  /** Whether the key on disk is protected (Windows only). */
  protected: boolean;
  recoveryKey: string | null;
  problem: string | null;
}

/** Facts she is using now, and the ones that have faded or been replaced (kept, but not used). */
export function splitFacts(view: MemoryView): { active: FactView[]; faded: FactView[] } {
  return {
    active: view.facts.filter((f) => !f.archived),
    faded: view.facts.filter((f) => f.archived),
  };
}

/** A short label for a faded fact: why it is not in use. */
export function fadedReason(fact: FactView): string {
  return fact.superseded ? "replaced by something newer" : "faded with time";
}

/** The line under the on/off box: honest about whether anything is kept and where. */
export function memoryNote(
  view: Pick<MemoryView, "enabled" | "saved" | "turnCount" | "locked" | "protected">,
): string {
  if (view.locked) {
    return "Her saved memory could not be opened, so she has left it untouched and is not remembering anything new.";
  }
  const kept =
    view.turnCount === 1 ? "1 exchange kept" : `${view.turnCount} exchanges kept`;
  if (!view.enabled) {
    return `Off: she learns and records nothing new, and tells no AI what she knows. ${kept} from before.`;
  }
  if (!view.saved) {
    return `${kept}, only until she quits (this run does not save).`;
  }
  return view.protected
    ? `${kept}, encrypted in a file on this computer.`
    : `${kept}, in an encrypted file, but on this system its key sits unprotected beside it.`;
}

/** The last exchanges as chat lines, oldest first, for showing when the window opens. */
export function earlierLines(view: MemoryView): { from: "you" | "her"; text: string }[] {
  const lines: { from: "you" | "her"; text: string }[] = [];
  for (const turn of view.recent) {
    if (turn.user.trim() !== "") lines.push({ from: "you", text: turn.user });
    if (turn.her.trim() !== "") lines.push({ from: "her", text: turn.her });
  }
  return lines;
}
