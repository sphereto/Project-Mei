// Telling a poke from a double-click. A single click on her is a poke; a second one soon after opens the chat.

/** The second click must come this soon (milliseconds) and this close (pixels) to the first. */
// The times given are when each click happened (the event's timeStamp), so a slow frame cannot break a double-click.
const DOUBLE_MS = 400;
const DOUBLE_PX = 24;

export class DoubleClick {
  private last: { ms: number; x: number; y: number } | null = null;

  /** Records a click; true when it completes a double-click. A third click starts over. */
  click(nowMs: number, x: number, y: number): boolean {
    const last = this.last;
    if (last && nowMs - last.ms <= DOUBLE_MS && Math.hypot(x - last.x, y - last.y) <= DOUBLE_PX) {
      this.last = null;
      return true;
    }
    this.last = { ms: nowMs, x, y };
    return false;
  }

  /** A drag in between means the next click is a first click again. */
  reset(): void {
    this.last = null;
  }
}
