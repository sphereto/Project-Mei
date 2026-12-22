// The AI settings panel's logic, apart from the page so it can be tested without a browser.
//
// The key is write-only: the page can send a new one and ask whether one is stored, but never reads it back.

export type ProviderChoice = "off" | "anthropic" | "openai";

/** Exactly the shape the app saves (settings.json); names must match the Rust side. */
export interface Settings {
  provider: ProviderChoice;
  model: string;
  baseUrl: string;
  monthlyCapUsd: number | null;
  priceIn: number | null;
  priceOut: number | null;
  /** Whether she keeps what you talk about. Changed from the memory panel, carried along unchanged here. */
  remember: boolean;
}

export interface SettingsView {
  settings: Settings;
  hasKey: boolean;
  keyStorage: "secure" | "session";
  envOverride: boolean;
  canSave: boolean;
}

/** What is in the form boxes: all text, as typed. */
export interface FormValues {
  provider: string;
  model: string;
  baseUrl: string;
  cap: string;
  priceIn: string;
  priceOut: string;
}

export function formFrom(settings: Settings): FormValues {
  const text = (n: number | null): string => (n === null ? "" : String(n));
  return {
    provider: settings.provider,
    model: settings.model,
    baseUrl: settings.baseUrl,
    cap: text(settings.monthlyCapUsd),
    priceIn: text(settings.priceIn),
    priceOut: text(settings.priceOut),
  };
}

function money(label: string, text: string): { value: number | null } | { error: string } {
  const t = text.trim();
  if (t === "") return { value: null };
  const n = Number(t);
  if (!Number.isFinite(n) || n < 0) return { error: `${label} must be a number of dollars, zero or more.` };
  return { value: n };
}

/** Turns the form into settings, or says what to fix. (The Rust side checks the whole combination again.) */
export function settingsFrom(form: FormValues, remember = true): { settings: Settings } | { error: string } {
  if (form.provider !== "off" && form.provider !== "anthropic" && form.provider !== "openai") {
    return { error: "Choose a service." };
  }
  const cap = money("The monthly cap", form.cap);
  if ("error" in cap) return cap;
  const priceIn = money("The input price", form.priceIn);
  if ("error" in priceIn) return priceIn;
  const priceOut = money("The output price", form.priceOut);
  if ("error" in priceOut) return priceOut;
  return {
    settings: {
      provider: form.provider,
      model: form.model.trim(),
      baseUrl: form.baseUrl.trim(),
      monthlyCapUsd: cap.value,
      priceIn: priceIn.value,
      priceOut: priceOut.value,
      remember,
    },
  };
}

/** Which boxes matter for the chosen service. */
export function fieldsFor(provider: string): { model: boolean; baseUrl: boolean; key: boolean; prices: boolean; cap: boolean } {
  const on = provider === "anthropic" || provider === "openai";
  return { model: on, baseUrl: on, key: on, prices: on, cap: on };
}

/** The line under the key box: honest about where the key goes. */
export function keyNote(view: Pick<SettingsView, "hasKey" | "keyStorage">): string {
  const where =
    view.keyStorage === "secure"
      ? "kept in Windows Credential Manager"
      : "kept in memory only until she quits (this system has no secure store)";
  return view.hasKey
    ? `A key is stored, ${where}. Type a new one to replace it.`
    : `No key stored. Once saved it is ${where}. Local servers need none.`;
}
