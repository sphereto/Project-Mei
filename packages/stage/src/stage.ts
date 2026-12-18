import * as THREE from "three";
import type { Character } from "./character";
import { capsulesFromSegments, shapesChanged, type Shape } from "./hitmap";
import type { Host } from "./host";
import { BlinkScheduler, Smoothed, breathing, gazeToward } from "./motion";
import { PRESETS, TierGovernor, type Quality, type Tier } from "./presets";

/**
 * Screen pixels per meter. A 1.6 m character is 320 px tall. The scene itself is measured in meters (the camera does
 * the scaling), because spring-bone physics for hair and cloth assumes real-world units.
 */
export const PX_PER_METER = 200;
/** Where she stands: this many pixels from the right edge of the screen. */
const RIGHT_MARGIN_PX = 170;
/** Gap between her feet and the bottom of the screen, roughly a taskbar. */
const FLOOR_MARGIN_PX = 48;
/** Distance from her at which the pointer counts as "near" for render tiers. */
const NEAR_PX = 450;
/** How often the hit-map may be republished (milliseconds). */
const HIT_PUBLISH_MS = 33;

export interface StageOptions {
  canvas: HTMLCanvasElement;
  debugCanvas: HTMLCanvasElement | null;
  host: Host;
  quality: Quality;
}

export class Stage {
  private readonly renderer: THREE.WebGLRenderer;
  private readonly scene = new THREE.Scene();
  private readonly camera = new THREE.OrthographicCamera(0, 1, 1, 0, -20, 20);
  private readonly governor = new TierGovernor(performance.now());
  private readonly blink = new BlinkScheduler();
  private readonly yaw = new Smoothed();
  private readonly pitch = new Smoothed();
  private readonly lookTarget = new THREE.Vector3();

  private character: Character | null = null;
  private width = 1;
  private height = 1;
  private cursor: { x: number; y: number } | null = null;
  private visible = true;
  private tier: Tier = "ACTIVE";
  private lastFrameMs = performance.now();
  private startMs = performance.now();
  private lastPublishMs = 0;
  private lastShapes: Shape[] | null = null;
  private shapes: Shape[] = [];
  private firstFrameDone = false;
  private frames = 0;
  private fpsWindowStart = performance.now();
  private measuredFps = 0;
  private timer: number | undefined;

  constructor(private readonly options: StageOptions) {
    const preset = PRESETS[options.quality];
    this.renderer = new THREE.WebGLRenderer({
      canvas: options.canvas,
      alpha: true,
      antialias: preset.antialias,
      premultipliedAlpha: true,
      powerPreference: "low-power",
    });
    this.renderer.setClearColor(0x000000, 0);

    const key = new THREE.DirectionalLight(0xffffff, 2.2);
    key.position.set(-1.5, 3, 4);
    this.scene.add(key, new THREE.AmbientLight(0xffffff, 1.1));

    options.host.onCursor((p) => (this.cursor = p));
    options.host.onVisibility((visible) => {
      this.visible = visible;
      if (visible) this.schedule(0);
    });
    window.addEventListener("resize", () => this.resize());
    this.resize();
  }

  setCharacter(character: Character): void {
    if (this.character) {
      this.scene.remove(this.character.root);
      this.character.dispose();
    }
    this.character = character;
    this.scene.add(character.root);
    this.placeCharacter();
  }

  /** Stands her near the lower right, feet just above the taskbar line. y grows upward in the scene. */
  private placeCharacter(): void {
    const character = this.character;
    if (!character) return;
    character.root.position.set((this.width - RIGHT_MARGIN_PX) / PX_PER_METER, FLOOR_MARGIN_PX / PX_PER_METER, 0);
    character.root.updateMatrixWorld(true);
    // Hair and cloth remember where they were; after a move they must start from the new place.
    character.resetPhysics();
  }

  get currentTier(): Tier {
    return this.tier;
  }

  start(): void {
    this.schedule(0);
  }

  private resize(): void {
    this.width = Math.max(1, window.innerWidth);
    this.height = Math.max(1, window.innerHeight);
    const ratio = window.devicePixelRatio * PRESETS[this.options.quality].renderScale;
    this.renderer.setPixelRatio(ratio);
    this.renderer.setSize(this.width, this.height, false);
    this.camera.left = 0;
    this.camera.right = this.width / PX_PER_METER;
    this.camera.top = this.height / PX_PER_METER;
    this.camera.bottom = 0;
    this.camera.updateProjectionMatrix();
    this.placeCharacter();
    const debug = this.options.debugCanvas;
    if (debug) {
      debug.width = this.width;
      debug.height = this.height;
    }
  }

  /** Draws the next frame after the delay the current tier calls for. */
  private schedule(delayMs: number): void {
    if (this.timer !== undefined) window.clearTimeout(this.timer);
    // The window starts hidden, and browsers do not run animation frames for hidden pages, so the very first
    // frame must not wait for one: it is drawn straight from the timer, then the window is shown. After that,
    // animation frames keep drawing in step with the display.
    this.timer = window.setTimeout(() => {
      if (this.firstFrameDone) window.requestAnimationFrame(() => this.frame());
      else this.frame();
    }, delayMs);
  }

  /** Screen position (CSS px, y down) of a world point. */
  private toScreen(p: THREE.Vector3): { x: number; y: number } {
    const v = p.clone().project(this.camera);
    return { x: ((v.x + 1) / 2) * this.width, y: ((1 - v.y) / 2) * this.height };
  }

  private frame(): void {
    const now = performance.now();
    const character = this.character;
    if (!character) {
      this.schedule(100);
      return;
    }

    const dt = Math.min((now - this.lastFrameMs) / 1000, 0.5);
    this.lastFrameMs = now;
    const time = (now - this.startMs) / 1000;

    // Where is her head on screen, and how far is the pointer?
    const headWorld = character.headPosition(new THREE.Vector3());
    const head = this.toScreen(headWorld);
    const distance = this.cursor ? Math.hypot(this.cursor.x - head.x, this.cursor.y - head.y) : Infinity;

    this.tier = this.governor.update(now, { hidden: !this.visible, engaged: distance < NEAR_PX });
    const fps = PRESETS[this.options.quality].fps[this.tier];
    if (fps === 0) return; // suspended: stop drawing; the visibility event restarts the loop

    const target = gazeToward(head, this.cursor);
    this.lookTarget.set(
      (this.cursor?.x ?? head.x) / PX_PER_METER,
      (this.height - (this.cursor?.y ?? head.y)) / PX_PER_METER,
      headWorld.z + 2.5, // 2.5 m in front of her, so her eyes converge gently
    );
    character.update({
      dt,
      time,
      gaze: { yaw: this.yaw.step(target.yaw, dt, 9), pitch: this.pitch.step(target.pitch, dt, 9) },
      blink: this.blink.update(dt),
      breath: breathing(time),
      lookTarget: this.lookTarget,
    });

    this.renderer.render(this.scene, this.camera);
    if (!this.firstFrameDone) {
      this.firstFrameDone = true;
      this.options.host.ready();
    }

    this.publishHitShapes(now, character);
    this.drawDebug(character);
    this.trackFps(now);
    this.schedule(Math.max(0, 1000 / fps - (performance.now() - now)));
  }

  private publishHitShapes(now: number, character: Character): void {
    if (now - this.lastPublishMs < HIT_PUBLISH_MS) return;
    this.lastPublishMs = now;
    const segments = character.segments().map((s) => ({
      a: this.toScreen(s.a),
      b: this.toScreen(s.b),
      r: s.radius * PX_PER_METER,
    }));
    this.shapes = capsulesFromSegments(segments);
    if (shapesChanged(this.lastShapes, this.shapes)) {
      this.lastShapes = this.shapes;
      this.options.host.publishHitShapes(this.shapes);
    }
  }

  private trackFps(now: number): void {
    this.frames++;
    if (now - this.fpsWindowStart >= 1000) {
      this.measuredFps = (this.frames * 1000) / (now - this.fpsWindowStart);
      this.frames = 0;
      this.fpsWindowStart = now;
    }
  }

  /** `?debug=1`: outlines the hit-map and shows tier, fps and model name. */
  private drawDebug(character: Character): void {
    const canvas = this.options.debugCanvas;
    const ctx = canvas?.getContext("2d");
    if (!canvas || !ctx) return;
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    ctx.lineWidth = 2;
    ctx.strokeStyle = "rgba(0, 220, 120, 0.9)";
    ctx.fillStyle = "rgba(0, 220, 120, 0.12)";
    for (const s of this.shapes) {
      if (s.kind !== "capsule") continue;
      ctx.beginPath();
      ctx.arc(s.ax, s.ay, s.r, 0, Math.PI * 2);
      ctx.arc(s.bx, s.by, s.r, 0, Math.PI * 2);
      ctx.fill();
      ctx.beginPath();
      ctx.moveTo(s.ax, s.ay);
      ctx.lineTo(s.bx, s.by);
      ctx.stroke();
    }
    ctx.fillStyle = "rgba(0, 0, 0, 0.7)";
    ctx.fillRect(8, 8, 330, 78);
    ctx.fillStyle = "#fff";
    ctx.font = "14px monospace";
    ctx.fillText(`model: ${character.label}`, 16, 28);
    ctx.fillText(`quality: ${this.options.quality}   tier: ${this.tier}`, 16, 48);
    ctx.fillText(`fps: ${this.measuredFps.toFixed(1)}   host: ${this.options.host.kind}`, 16, 68);
  }
}
