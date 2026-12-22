// The chat window. An ordinary page: a transcript, a box to type in, and a Send button.
//
// What you type goes to the engine with `chat_send`. Her words come back as `said` events, the same ones that
// become subtitles on the Stage, so lines she says on her own (while she rests, or when she wakes) show up here too.

import { Transcript, describeAi, type AiView } from "./chatlog";
import { earlierLines, fadedReason, memoryNote, splitFacts, type FactView, type MemoryView } from "./memoryview";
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
  note.textContent = "Say hello. She answers in her own words.";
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

/** The last few exchanges from before, dimmed, above whatever is said now. */
function showEarlier(view: MemoryView | null): void {
  // Called again after something is forgotten, so take the old copies off the screen first.
  log.querySelectorAll(".line.earlier, .divider").forEach((old) => old.remove());
  if (!view) return;
  const lines = earlierLines(view);
  if (lines.length === 0) return;
  log.querySelector(".empty")?.remove();
  const bubbles = lines.map((line) => {
    const bubble = document.createElement("div");
    bubble.className = `line ${line.from} earlier`;
    bubble.textContent = line.text;
    return bubble;
  });
  const divider = document.createElement("div");
  divider.className = "divider";
  divider.textContent = "earlier";
  // Above anything said since the window opened.
  log.prepend(...bubbles, divider);
  log.scrollTop = log.scrollHeight;
}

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
  showEarlier(await invoke<MemoryView>("memory_get").catch(() => null));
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

/** The "remember" choice as last loaded. The AI panel sends it back unchanged; the memory panel is what changes it. */
let rememberNow = true;

function fillForm(view: SettingsView): void {
  rememberNow = view.settings.remember;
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
    }, rememberNow);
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

// ---- the memory panel ----------------------------------------------------------------------------

const memoryPanel = $<HTMLElement>("memory");
const memoryBtn = $<HTMLButtonElement>("memorybtn");
const memMsg = $<HTMLElement>("memmsg");
const forgetAll = $<HTMLButtonElement>("forgetall");
const FORGET_ALL_LABEL = "Forget everything";
let forgetAllTimer: number | undefined;

function factRow(fact: FactView, faded: boolean, act: (action: "forget" | "restore", id: number) => void): HTMLLIElement {
  const row = document.createElement("li");
  if (faded) row.className = "faded";
  const what = document.createElement("span");
  what.className = "what";
  what.textContent = fact.sentence; // textContent: what you told her is not markup
  if (faded) {
    const why = document.createElement("small");
    why.textContent = fadedReason(fact);
    what.append(why);
  }
  row.append(what);
  const button = (label: string, action: "forget" | "restore"): void => {
    const b = document.createElement("button");
    b.type = "button";
    b.textContent = label;
    b.setAttribute("aria-label", `${label}: ${fact.sentence}`);
    b.addEventListener("click", () => act(action, fact.id));
    row.append(b);
  };
  if (faded && !fact.superseded) button("Restore", "restore");
  button("Forget", "forget");
  return row;
}

function fillMemory(view: MemoryView, act: (action: "forget" | "restore", id: number) => void): void {
  $<HTMLInputElement>("remembering").checked = view.enabled;
  $<HTMLElement>("memnote").textContent = memoryNote(view);
  $<HTMLElement>("lockedbox").hidden = !view.locked;
  $<HTMLElement>("knownbox").hidden = view.locked;
  memoryPanel.dataset["locked"] = String(view.locked);
  $<HTMLElement>("recoverybox").hidden = view.locked || !view.saved;
  const { active, faded } = splitFacts(view);
  const known = $<HTMLUListElement>("known");
  known.replaceChildren(...active.map((f) => factRow(f, false, act)));
  if (active.length === 0) {
    const none = document.createElement("li");
    none.className = "none";
    none.textContent = "Nothing yet. Tell her your name, or where you live.";
    known.append(none);
  }
  $<HTMLElement>("fadedbox").style.display = faded.length === 0 ? "none" : "";
  $<HTMLUListElement>("faded").replaceChildren(...faded.map((f) => factRow(f, true, act)));
}

async function setUpMemory(): Promise<void> {
  const { invoke } = await import("@tauri-apps/api/core");
  const show = (view: MemoryView): void => fillMemory(view, (action, id) => void edit(action, id));
  const reload = async (): Promise<void> => show(await invoke<MemoryView>("memory_get"));
  const failed = (error: unknown): void => {
    memMsg.textContent = String(error);
  };
  const edit = async (action: string, id?: number): Promise<void> => {
    memMsg.textContent = "";
    await invoke<MemoryView>("memory_edit", { action, id: id ?? null })
      .then((view) => {
        show(view);
        // Only refresh the dimmed lines if this window showed some from before; lines said just now stay on screen.
        if (action !== "restore" && log.querySelector(".line.earlier")) showEarlier(view);
      })
      .catch(failed);
  };
  const resetForgetAll = (): void => {
    window.clearTimeout(forgetAllTimer);
    forgetAll.textContent = FORGET_ALL_LABEL;
    forgetAll.classList.remove("danger");
  };
  // The key is on screen only between asking for it and leaving the panel.
  const keyText = $<HTMLElement>("keytext");
  const hideKey = (): void => {
    keyText.textContent = "";
    keyText.hidden = true;
  };
  $<HTMLButtonElement>("showkey").addEventListener("click", () => {
    invoke<MemoryView>("memory_edit", { action: "recoveryKey", id: null })
      .then((view) => {
        if (!view.recoveryKey) return;
        keyText.textContent = `${view.recoveryKey}\nWrite this down and keep it somewhere else. It opens her memory if Windows cannot.`;
        keyText.style.whiteSpace = "pre-line";
        keyText.hidden = false;
      })
      .catch(failed);
  });
  $<HTMLButtonElement>("unlock").addEventListener("click", () => {
    const input = $<HTMLInputElement>("unlockkey");
    invoke<MemoryView>("memory_edit", { action: "unlock", id: null, key: input.value })
      .then((view) => {
        show(view);
        memMsg.textContent = view.problem ?? "Unlocked.";
        if (!view.problem) {
          input.value = "";
          showEarlier(view);
        }
      })
      .catch(failed);
  });
  const toggle = (open: boolean): void => {
    hideKey();
    memoryPanel.classList.toggle("open", open);
    memoryBtn.setAttribute("aria-expanded", String(open));
    memMsg.textContent = "";
    resetForgetAll();
    if (open) {
      panel.classList.remove("open"); // one panel at a time
      gear.setAttribute("aria-expanded", "false");
      void reload().catch(failed);
    }
  };
  memoryBtn.addEventListener("click", () => toggle(!memoryPanel.classList.contains("open")));
  $<HTMLButtonElement>("memclose").addEventListener("click", () => toggle(false));
  $<HTMLInputElement>("remembering").addEventListener("change", (event) => {
    const enabled = (event.target as HTMLInputElement).checked;
    invoke<MemoryView>("memory_set_enabled", { enabled })
      .then(show)
      .catch((error) => {
        failed(error);
        void reload().catch(failed);
      });
  });
  // Wiping everything takes two clicks: the first asks, the second (within five seconds) does it.
  forgetAll.addEventListener("click", () => {
    if (!forgetAll.classList.contains("danger")) {
      // While locked this destroys what a recovery key could still have opened, so say that.
      forgetAll.textContent =
        memoryPanel.dataset["locked"] === "true" ? "Delete the locked memory for good?" : "Really forget everything?";
      forgetAll.classList.add("danger");
      forgetAllTimer = window.setTimeout(resetForgetAll, 5000);
      return;
    }
    resetForgetAll();
    void edit("forgetAll").then(() => {
      memMsg.textContent = "She has forgotten everything.";
    });
  });
  // Opening the settings panel closes this one.
  gear.addEventListener("click", () => memoryPanel.classList.remove("open"));
}

if ("__TAURI_INTERNALS__" in window) void setUpMemory();
else memoryBtn.hidden = true;

// ---- how she behaves -------------------------------------------------------------------------------

async function setUpHer(): Promise<void> {
  const { invoke } = await import("@tauri-apps/api/core");
  const gravity = $<HTMLInputElement>("gravity");
  const life = $<HTMLInputElement>("life");
  const message = $<HTMLElement>("hermsg");
  const load = async (): Promise<void> => {
    const view = await invoke<{ gravity: boolean; lifeSimulation: boolean; canSave: boolean }>("her_get");
    gravity.checked = view.gravity;
    life.checked = view.lifeSimulation;
    message.textContent = view.canSave ? "" : "This run does not save these choices.";
  };
  // Each box applies as soon as it is ticked; there is no Save button for these.
  const apply = (): void => {
    invoke("her_set", { gravity: gravity.checked, lifeSimulation: life.checked }).catch((error) => {
      message.textContent = String(error);
    });
  };
  gravity.addEventListener("change", apply);
  life.addEventListener("change", apply);
  await load();
}

if ("__TAURI_INTERNALS__" in window) void setUpHer();

void start();
