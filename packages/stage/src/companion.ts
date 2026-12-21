// The chat window. An ordinary page: a transcript, a box to type in, and a Send button.
//
// What you type goes to the engine with `chat_send`. Her words come back as `said` events, the same ones that
// become subtitles on the Stage, so lines she says on her own (while she rests, or when she wakes) show up here too.

import { Transcript, describeAi, type AiView } from "./chatlog";
import { fieldsFor, formFrom, keyNote, settingsFrom, type SettingsView } from "./aisettings";

const log = document.getElementById("log") as HTMLDivElement;
const form = document.getElementById("form") as HTMLFormElement;
const input = document.getElementById("text") as HTMLInputElement;
const send = document.getElementById("send") as HTMLButtonElement;

const meter = document.getElementById("meter") as HTMLParagraphElement;

const transcript = new Transcript();

/** The "..." shown while she is thinking about an answer. Not part of the transcript. */
let thinking: HTMLDivElement | null = null;
let thinkingTimer: number | undefined;
const THINKING_GIVE_UP_MS = 20_000;

function showThinking(): void {
  hideThinking();
  thinking = document.createElement("div");
  thinking.className = "line her thinking";
  thinking.textContent = "\u2026";
  log.append(thinking);
  log.scrollTop = log.scrollHeight;
  thinkingTimer = window.setTimeout(hideThinking, THINKING_GIVE_UP_MS);
}

function hideThinking(): void {
  window.clearTimeout(thinkingTimer);
  thinking?.remove();
  thinking = null;
}

function showMeter(view: AiView): void {
  const footer = describeAi(view);
  meter.textContent = footer.text;
  meter.className = footer.level;
}

function showEmptyNote(): void {
  const note = document.createElement("div");
  note.className = "empty";
  note.textContent = "Say hello. She answers in her own words, and she may speak up on her own too.";
  log.append(note);
}

function append(from: "you" | "her", text: string): void {
  const line = transcript.add(from, text);
  if (!line) return;
  log.querySelector(".empty")?.remove();
  if (from === "her") hideThinking();
  const bubble = document.createElement("div");
  bubble.className = `line ${line.from}`;
  bubble.textContent = line.text; // textContent, never innerHTML: what she or you type is not markup
  if (thinking) log.insertBefore(bubble, thinking);
  else log.append(bubble);
  log.scrollTop = log.scrollHeight;
}

showEmptyNote();

async function start(): Promise<void> {
  // Opened in a plain browser (for example `vite dev` without Tauri): chat with a canned echo so the page can be seen.
  if (!("__TAURI_INTERNALS__" in window)) {
    form.addEventListener("submit", (event) => {
      event.preventDefault();
      append("you", input.value);
      append("her", "(no engine here: open this from the app)");
      showMeter({ enabled: false, provider: "", status: null });
      input.value = "";
    });
    return;
  }
  const { invoke } = await import("@tauri-apps/api/core");
  const { listen } = await import("@tauri-apps/api/event");
  const refreshMeter = (): void => {
    invoke<AiView>("ai_status")
      .then(showMeter)
      .catch(() => {});
  };
  await listen<{ text: string }>("said", (event) => append("her", event.payload.text));
  await listen("ai-changed", refreshMeter);
  refreshMeter();
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    const text = input.value.trim();
    if (text === "") return;
    input.value = "";
    append("you", text);
    showThinking();
    send.disabled = true;
    invoke("chat_send", { text })
      .catch((error) => {
        hideThinking();
        append("her", `(could not send: ${String(error)})`);
      })
      .finally(() => {
        send.disabled = false;
        input.focus();
      });
  });
}

// ---- the AI settings panel -----------------------------------------------------------------------

const $ = <T extends HTMLElement>(id: string): T => document.getElementById(id) as T;
const panel = $<HTMLElement>("settings");
const gear = $<HTMLButtonElement>("gear");
const message = $<HTMLDivElement>("settingsmsg");
const providerBox = $<HTMLSelectElement>("provider");

function say(text: string, kind: "error" | "ok" | ""): void {
  message.textContent = text;
  message.className = kind;
}

function updateFields(): void {
  const f = fieldsFor(providerBox.value);
  $<HTMLElement>("fields").style.display = f.model ? "" : "none";
}

function fillForm(view: SettingsView): void {
  const form = formFrom(view.settings);
  providerBox.value = form.provider;
  $<HTMLInputElement>("model").value = form.model;
  $<HTMLInputElement>("baseUrl").value = form.baseUrl;
  $<HTMLInputElement>("cap").value = form.cap;
  $<HTMLInputElement>("priceIn").value = form.priceIn;
  $<HTMLInputElement>("priceOut").value = form.priceOut;
  $<HTMLInputElement>("key").value = "";
  $<HTMLElement>("keynote").textContent = keyNote(view);
  $<HTMLElement>("envnote").hidden = !view.envOverride;
  $<HTMLButtonElement>("save").disabled = !view.canSave;
  $<HTMLButtonElement>("forget").disabled = !view.hasKey;
  if (!view.canSave) say("This run has nowhere to save settings.", "error");
  updateFields();
}

async function setUpSettings(): Promise<void> {
  const { invoke } = await import("@tauri-apps/api/core");
  const reload = async (): Promise<void> => fillForm(await invoke<SettingsView>("ai_settings_get"));
  const toggle = (open: boolean): void => {
    panel.classList.toggle("open", open);
    gear.setAttribute("aria-expanded", String(open));
    if (open) void reload();
  };
  gear.addEventListener("click", () => toggle(!panel.classList.contains("open")));
  $<HTMLButtonElement>("close").addEventListener("click", () => toggle(false));
  providerBox.addEventListener("change", updateFields);
  $<HTMLButtonElement>("save").addEventListener("click", () => {
    const parsed = settingsFrom({
      provider: providerBox.value,
      model: $<HTMLInputElement>("model").value,
      baseUrl: $<HTMLInputElement>("baseUrl").value,
      cap: $<HTMLInputElement>("cap").value,
      priceIn: $<HTMLInputElement>("priceIn").value,
      priceOut: $<HTMLInputElement>("priceOut").value,
    });
    if ("error" in parsed) return say(parsed.error, "error");
    const key = $<HTMLInputElement>("key").value;
    invoke("ai_settings_save", { settings: parsed.settings, key: key === "" ? null : key })
      .then(async () => {
        await reload();
        say("Saved.", "ok");
      })
      .catch((error) => say(String(error), "error"));
  });
  $<HTMLButtonElement>("forget").addEventListener("click", () => {
    invoke("ai_key_forget")
      .then(async () => {
        await reload();
        say("Key forgotten.", "ok");
      })
      .catch((error) => say(String(error), "error"));
  });
}

if ("__TAURI_INTERNALS__" in window) void setUpSettings();
else gear.hidden = true;

void start();
