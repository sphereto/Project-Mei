// The chat window's transcript, kept apart from the page so it can be tested without a browser.

export interface ChatLine {
  from: "you" | "her";
  text: string;
}

/** Keeps the latest lines only, so a long evening of chatting does not grow without limit. */
export const MAX_LINES = 200;

export class Transcript {
  private items: ChatLine[] = [];

  get lines(): readonly ChatLine[] {
    return this.items;
  }

  add(from: ChatLine["from"], text: string): ChatLine | null {
    const clean = text.trim();
    if (clean === "") return null;
    const line = { from, text: clean };
    this.items.push(line);
    if (this.items.length > MAX_LINES) this.items.splice(0, this.items.length - MAX_LINES);
    return line;
  }
}

/** What the engine reports for the footer (see `ai_status` in the app). */
export interface AiView {
  enabled: boolean;
  provider: string;
  status: null | {
    spentUsd: number;
    capUsd: number;
    todayUsd: number;
    dailyLimitUsd: number;
    percent: number;
    level: "ok" | "warn" | "high" | "stopped" | "paused";
  };
}

export interface Footer {
  text: string;
  /** For colouring: "off" (no AI), or the budget level. */
  level: "off" | "ok" | "warn" | "high" | "stopped" | "paused";
}

function usd(x: number): string {
  // Tiny amounts matter for a meter that starts at zero: show four decimals under a cent.
  return x > 0 && x < 0.01 ? `$${x.toFixed(4)}` : `$${x.toFixed(2)}`;
}

/** The one line under the message box: is an AI connected, and how much of the month's budget is used. */
export function describeAi(view: AiView): Footer {
  if (!view.enabled || !view.status) {
    return { text: "No AI connected. She answers in her own words.", level: "off" };
  }
  const s = view.status;
  const spent = `${usd(s.spentUsd)} of ${usd(s.capUsd)} this month`;
  switch (s.level) {
    case "stopped":
      return { text: `Budget reached (${spent}). She answers in her own words.`, level: "stopped" };
    case "paused":
      return {
        text: `Daily limit reached (${usd(s.todayUsd)} today). Back to her own words until tomorrow.`,
        level: "paused",
      };
    default:
      return { text: `AI: ${view.provider} · ${spent}`, level: s.level };
  }
}
