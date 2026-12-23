// The words and times the Plans panel shows, kept apart from the page so they can be tested without a browser.

export type Repeat = "once" | "daily" | "weekdays" | "weekly";

/** What the engine reports (see `plans_get` in the app). */
export interface PlansView {
  reminders: { id: number; text: string; atMs: number; repeat: Repeat; ringing: boolean }[];
  todos: { id: number; text: string; done: boolean }[];
  saved: boolean;
  problem: string | null;
}

const REPEATS: Record<Repeat, string> = {
  once: "",
  daily: "every day",
  weekdays: "weekdays",
  weekly: "every week",
};

const midnight = (ms: number): number => new Date(ms).setHours(0, 0, 0, 0);

/** "Today 5:00 PM", "Tomorrow 9:00 AM · every day", "Mon 4 Jan 2:00 PM". */
export function plansWhen(atMs: number, nowMs: number, repeat: Repeat = "once"): string {
  // Rounded, because a day with a clock change is not exactly 24 hours.
  const days = Math.round((midnight(atMs) - midnight(nowMs)) / 86_400_000);
  const at = new Date(atMs);
  const day =
    days === 0
      ? "Today"
      : days === 1
        ? "Tomorrow"
        : days === -1
          ? "Yesterday"
          : at.toLocaleDateString("en-GB", { weekday: "short", day: "numeric", month: "short" });
  const time = at.toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" });
  return [`${day} ${time}`, REPEATS[repeat]].filter(Boolean).join(" · ");
}

/** A starting value for the "when" box: the next round five minutes, at least ten minutes away, in local time. */
export function dueSoon(now: Date): string {
  const at = new Date(now.getTime() + 10 * 60_000);
  at.setMinutes(Math.ceil(at.getMinutes() / 5) * 5, 0, 0);
  const two = (n: number): string => String(n).padStart(2, "0");
  return `${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())}T${two(at.getHours())}:${two(at.getMinutes())}`;
}
