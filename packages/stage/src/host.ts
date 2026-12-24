// The bridge between the renderer and whatever hosts it: the Tauri shell (real use) or a plain browser tab
// (development and tests). The rest of the code only talks to this interface.

import { CLIP_SLOTS, type ClipSlot } from "./clips";
import type { Shape } from "./hitmap";
import type { BodyEvent, BodyView, Directive, EngineEvent, Floor, Perch } from "./locomotion";

export interface CursorPoint {
  x: number;
  y: number;
}

export interface RendererOptions {
  /** How far above the bottom of the screen her feet rest. Optional: the engine and renderer share this number. */
  floorMarginPx?: number;
  debug: boolean;
  quality: string | null;
  /** How big to draw her, as a share of the normal size. */
  size: number;
  /** `?idle=stretch` in a browser tab holds that gesture. */
  idlePreview?: string | null;
}

export interface Host {
  readonly kind: "tauri" | "browser";
  /** Cursor position in CSS pixels from the window's top-left, even while clicks fall through. */
  onCursor(callback: (point: CursorPoint) => void): void;
  /** Called with false when a full-screen app is in front, true when she may draw again. */
  onVisibility(callback: (visible: boolean) => void): void;
  /** Tells the native side where she is, so it knows when to accept mouse input. */
  publishHitShapes(shapes: Shape[]): void;
  /** The first frame is on screen; the native side may show the window. */
  ready(): void;
  /** Start-up options: from environment variables in the app, from the query string in a browser tab. */
  options(): Promise<RendererOptions>;
  /** Sends a line to the terminal that started the app (the Stage window has no visible console). */
  log(message: string): void;
  /** Raw bytes of the development model, or null when there is none. */
  loadModel(): Promise<ArrayBuffer | null>;
  /** The slots the user has put an animation clip in. */
  listClips(): Promise<ClipSlot[]>;
  /** The bytes of one of those clips. */
  loadClip(slot: ClipSlot): Promise<ArrayBuffer>;
  /** Tells the engine how much floor there is and learns where she is. Null when there is no engine to ask. */
  engineAttach(floor: Floor): Promise<BodyView | null>;
  /** Called whenever the engine starts a new activity. */
  onEngineEvent(callback: (event: EngineEvent) => void): void;
  /** The window edges she can sit on right now (empty when the host cannot see windows). */
  getSurfaces(): Promise<Perch[]>;
  /** Called whenever the window edges change. */
  onSurfaces(callback: (perches: Perch[]) => void): void;
  /** Tells the engine what the user did to her (picked her up, let go, poked her, came near). */
  bodyEvent(event: BodyEvent): void;
  /** Called when the user changes her size in the settings. */
  onSize(callback: (size: number) => void): void;
  /** She started or stopped speaking: the mouth timeline. */
  onMouth(callback: (frameMs: number, levels: number[]) => void): void;
  /** Words for her bubble that she does not say aloud, like "Listening…". A duration of 0 removes the bubble. */
  onCaption(callback: (text: string, durationMs: number) => void): void;
  /** Opens the chat window (she was double-clicked). */
  openChat(): void;
}

interface TauriWindow {
  __TAURI_INTERNALS__?: unknown;
}

export async function createHost(): Promise<Host> {
  const native = (window as unknown as TauriWindow).__TAURI_INTERNALS__ !== undefined;
  return native ? createTauriHost() : createBrowserHost();
}

async function createTauriHost(): Promise<Host> {
  const { invoke } = await import("@tauri-apps/api/core");
  const { listen } = await import("@tauri-apps/api/event");
  return {
    kind: "tauri",
    onCursor(callback) {
      void listen<CursorPoint>("cursor", (event) => callback(event.payload));
    },
    onVisibility(callback) {
      void listen<{ visible: boolean }>("visibility", (event) => callback(event.payload.visible));
    },
    publishHitShapes(shapes) {
      void invoke("set_hit_shapes", { shapes });
    },
    ready() {
      void invoke("stage_ready");
    },
    log(message) {
      void invoke("renderer_log", { message });
    },
    async options() {
      return invoke<RendererOptions>("renderer_options");
    },
    async loadModel() {
      try {
        return await invoke<ArrayBuffer>("read_dev_model");
      } catch {
        return null; // no model on disk: the placeholder figure is used
      }
    },
    async listClips() {
      try {
        return await invoke<ClipSlot[]>("list_animations");
      } catch {
        return [];
      }
    },
    async loadClip(slot) {
      return invoke<ArrayBuffer>("read_animation", { slot });
    },
    async engineAttach(floor) {
      try {
        return await invoke<BodyView>("engine_attach", {
          minX: floor.minX,
          maxX: floor.maxX,
          hideInset: floor.hideInset,
          peekInset: floor.peekInset,
        });
      } catch (error) {
        void invoke("renderer_log", { message: `engine attach failed: ${String(error)}` });
        return null;
      }
    },
    onEngineEvent(callback) {
      void listen<EngineEvent>("engine-event", (event) => callback(event.payload));
    },
    bodyEvent(event) {
      void invoke("engine_body_event", { event });
    },
    onMouth(callback) {
      void listen<{ frameMs: number; levels: number[] }>("mouth", (event) =>
        callback(event.payload.frameMs, event.payload.levels),
      );
    },
    onCaption(callback) {
      void listen<{ text: string; durationMs: number }>("caption", (event) =>
        callback(event.payload.text, event.payload.durationMs),
      );
    },
    onSize(callback) {
      void listen<number>("size", (event) => callback(event.payload));
    },
    openChat() {
      void invoke("open_chat");
    },
    async getSurfaces() {
      try {
        return await invoke<Perch[]>("get_surfaces");
      } catch {
        return [];
      }
    },
    onSurfaces(callback) {
      void listen<Perch[]>("surfaces", (event) => callback(event.payload));
    },
  };
}

/** A made-up window for `?demo=perch` in a browser tab: its top edge is 300 px above the floor. */
const demoPerch: Perch = { id: 1, left: 300, right: 900, y: 300, visible: [[300, 900]] };

function createBrowserHost(): Host {
  const params = new URLSearchParams(window.location.search);
  return {
    kind: "browser",
    onCursor(callback) {
      window.addEventListener("pointermove", (e) => callback({ x: e.clientX, y: e.clientY }));
    },
    onVisibility(callback) {
      document.addEventListener("visibilitychange", () => callback(!document.hidden));
    },
    onSize() {},
    onMouth() {},
    onCaption() {},
    openChat() {
      console.log("open chat");
    },
    publishHitShapes() {},
    ready() {},
    log(message) {
      console.log(message);
    },
    async options() {
      return { debug: params.get("debug") === "1", quality: params.get("quality"), size: Number(params.get("size") ?? 1), idlePreview: params.get("idle") };
    },
    async loadModel() {
      const url = params.get("model");
      if (!url) return null;
      const response = await fetch(url);
      return response.ok ? response.arrayBuffer() : null;
    },
    // `?clips=idle.stand,reaction.poke` loads `<slot>.vrma` files from beside the page.
    async listClips() {
      const names = (params.get("clips") ?? "").split(",");
      return CLIP_SLOTS.filter((slot) => names.includes(slot));
    },
    async loadClip(slot) {
      const response = await fetch(`${slot}.vrma`);
      if (!response.ok) throw new Error(`no file for ${slot}`);
      return response.arrayBuffer();
    },
    // A browser tab has no engine. `?walk=1` plays a back-and-forth walk so the animation can be looked at;
    // `?demo=rest|sleep|react-<kind>` shows her resting or reacting (the reaction is frozen part-way through);
    // `?demo=hide|peek` (left edge) or `?demo=hideRight|peekRight` shows her hiding; without any of these she just
    // stands at the right-hand end of the floor.
    async engineAttach(floor) {
      const startMs = 0;
      const demo = params.get("demo");
      let directive: Directive = { type: "stand", x: floor.maxX };
      if (params.get("walk") === "1") {
        directive = { type: "goTo", fromX: floor.minX, toX: floor.maxX, speedPxPerS: 100, startMs };
      } else if (demo === "rest" || demo === "sleep") {
        directive = { type: "settle", x: floor.maxX, pose: demo === "rest" ? "sit" : "sleep" };
      } else if (demo?.startsWith("react-")) {
        // Plays one reaction on a loop's worth of time: a long duration, started at engine time zero.
        directive = { type: "react", x: floor.maxX, kind: demo.slice(6), startMs: 0, durationMs: 1_000_000 };
      } else if (demo === "perch") {
        directive = { type: "perch", windowId: demoPerch.id, relX: 300, x: demoPerch.left + 300, y: demoPerch.y };
      } else if (demo && demo !== "say") {
        const side = demo.endsWith("Right") ? "right" : "left";
        const sign = side === "left" ? -1 : 1;
        const edge = side === "left" ? floor.minX : floor.maxX;
        directive = {
          type: "hide",
          side,
          hiddenX: edge + sign * floor.hideInset,
          peekX: edge + sign * floor.peekInset,
          peeking: demo.startsWith("peek"),
        };
      }
      return { nowMs: startMs, activity: "browser", floor, directive };
    },
    onEngineEvent(callback) {
      // `?demo=say` has her speak a line a moment after the page opens (a long one, so it can be looked at).
      if (params.get("demo") === "say") {
        window.setTimeout(() => {
          callback({
            // Older than the starting directive, so the body ignores it and only the words are used.
            atMs: -1,
            activity: "browser",
            directive: { type: "stand", x: 0 },
            say: { text: params.get("text") ?? "Welcome back! I missed you.", durationMs: 600_000 },
          });
        }, 600);
      }
    },
    bodyEvent() {},
    async getSurfaces() {
      return params.get("demo") === "perch" ? [demoPerch] : [];
    },
    onSurfaces() {},
  };
}
