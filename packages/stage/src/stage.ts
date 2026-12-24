import * as THREE from "three";
import { TARGET_HEIGHT_M, type Character } from "./character";
import { capsulesFromSegments, shapesChanged, type Shape } from "./hitmap";
import type { Host } from "./host";
import { BlinkScheduler, Smoothed, breathing, gazeToward } from "./motion";
import { BodyClock, edgeInsets, floorFor, walkPhase, type Floor, type Perch, type Pose } from "./locomotion";
import { PatDetector } from "./pat";
import { DoubleClick } from "./click";
import { CLIP_SLOTS, ClipBlender, wantedClip } from "./clips";
import { IdleDirector, IDLE_SECONDS, gesturePose, type IdleSlot } from "./idle";
import { SubtitleView } from "./subtitle";
import { NEUTRAL, emoteFor } from "./reactions";
import { Mouth } from "./mouth";
import { PRESETS, TierGovernor, type Quality, type Tier } from "./presets";

/**
 * Screen pixels per meter. A 1.6 m character is 320 px tall. The scene itself is measured in meters (the camera does
 * the scaling), because spring-bone physics for hair and cloth assumes real-world units. Her size setting multiplies
 * this number, so the model itself is never scaled.
 */
export const PX_PER_METER = 200;
/** The limits of her size setting (the native side enforces the same ones). */
const MIN_SIZE = 0.6;
const MAX_SIZE = 1.5;
/** The floor she may walk on stops this many pixels from the right edge of the screen. */
const RIGHT_MARGIN_PX = 170;
/** ...and this many pixels from the left edge. */
const LEFT_MARGIN_PX = 170;
/** How far she turns toward her walking direction (3/4 view), in radians. */
const WALK_TURN = 1.0;
/** Half the width of her body: how far her centre must be from an edge for her to be just out of sight. */
const HALF_BODY_PX = 60;
/** How much of her shows when she is hiding at a screen edge, and when she peeks out. */
const SLIVER_PX = 25;
const PEEK_PX = 90;
/** The pointer counts as near her hiding place inside this distance from the screen edge; it must go farther to leave. */
const NEAR_EDGE_ENTER_PX = 230;
const NEAR_EDGE_LEAVE_PX = 330;
/** A press that moves less than this is a poke, not a drag. */
const DRAG_THRESHOLD_PX = 6;
/** Gap between her feet and the bottom of the screen, roughly a taskbar. */
const FLOOR_MARGIN_PX = 48;
/** Distance from her at which the pointer counts as "near" for render tiers. */
const NEAR_PX = 450;
/** The pointer counts as "on her head" inside this distance from the head bone, for patting. */
const PAT_RADIUS_PX = 60;
/** How often the hit-map may be republished (milliseconds). */
const HIT_PUBLISH_MS = 33;

/** Where to draw her this frame. `y` is the height of her feet above the floor line, in px. */
interface Placement {
  x: number;
  y: number;
  walking: boolean;
  direction: number;
  held: boolean;
  /** Sitting on a window edge. */
  perched: boolean;
}

export interface StageOptions {
  canvas: HTMLCanvasElement;
  debugCanvas: HTMLCanvasElement | null;
  host: Host;
  quality: Quality;
  /** Height of the floor line above the bottom of the screen, when the host dictates it. */
  floorMarginPx?: number;
  /** How big to draw her, 1 being normal. */
  size?: number;
  /** Holds one idle gesture half way, so it can be looked at (a browser tab only). */
  idlePreview?: string | null;
}

export class Stage {
  private readonly renderer: THREE.WebGLRenderer;
  private readonly scene = new THREE.Scene();
  private readonly camera = new THREE.OrthographicCamera(0, 1, 1, 0, -20, 20);
  private readonly governor = new TierGovernor(performance.now());
  private readonly blink = new BlinkScheduler();
  private readonly mouth = new Mouth();
  private readonly yaw = new Smoothed();
  private readonly pitch = new Smoothed();
  private readonly lookTarget = new THREE.Vector3();
  private readonly body = new BodyClock();
  private readonly subtitles: SubtitleView;
  private readonly turn = new Smoothed();
  private readonly walkBlend = new Smoothed();
  private walkDistanceM = 0;
  private lastX: number | null = null;
  /** Smooths her slide in and out of hiding, which the engine only describes as "here" or "there". */
  private readonly slideX = new Smoothed();
  private wasHidden = false;
  /** What we last told the engine about the pointer being near her hiding place. */
  private reportedNear = false;
  /** The user's hand on her. Null when nobody is holding her. */
  private drag: { offsetX: number; offsetY: number; active: boolean; startX: number; startY: number } | null = null;
  /** Where she was last held, in Stage px (x) and px above the floor (y): where she stays until the engine reacts. */
  private heldAt = { x: 0, y: 0 };
  private nearTracking = false;
  /** Height of the floor line above the bottom of the screen. The engine tells us, so both agree. */
  private floorMargin = FLOOR_MARGIN_PX;
  /** Window edges as last reported, and the smoothed 0..1 "sitting" amount. */
  private surfaces: Perch[] = [];
  private readonly sit = new Smoothed();
  /** Sitting on the floor to rest, and the extra fold-forward of sleeping (both eased 0..1). */
  private readonly floorSit = new Smoothed();
  private readonly slump = new Smoothed();
  private readonly pats = new PatDetector();
  private readonly clicks = new DoubleClick();
  private readonly idle = new IdleDirector();
  private readonly clipBlender = new ClipBlender();

  private size = 1;
  private pxPerMeter = PX_PER_METER;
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
  /** She stays invisible (and unclickable) until the engine has said where she is. */
  private placed = false;
  /**
   * The native side sizes the window just after creating it, so for a moment the page can be tiny. Attaching then
   * would tell the engine she has no floor and make her jump to the left edge. This resolves once the window is wide
   * enough to have a floor (or after a short wait, so small browser tabs still work).
   */
  private readonly windowSized: Promise<void>;
  private markWindowSized: () => void = () => {};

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

    this.windowSized = new Promise((resolve) => {
      this.markWindowSized = resolve;
      window.setTimeout(resolve, 3000);
    });
    options.host.onCursor((p) => (this.cursor = p));
    this.setScale(options.size ?? 1);
    this.subtitles = new SubtitleView(this.scene, this.pxPerMeter);
    options.host.onSize((size) => this.setSize(size));
    options.host.onCaption((text, durationMs) => this.subtitles.show(text, durationMs, performance.now()));
    options.host.onMouth((frameMs, levels) => this.mouth.start(frameMs, levels, performance.now()));
    options.host.onEngineEvent((event) => {
      this.body.apply(event);
      if (event.say) {
        this.options.host.log(`says: ${event.say.text}`);
        this.subtitles.show(event.say.text, event.say.durationMs, performance.now());
      }
    });
    if (options.floorMarginPx) this.floorMargin = options.floorMarginPx;
    options.host.onSurfaces((perches) => (this.surfaces = perches));
    options.canvas.addEventListener("pointerdown", (e) => this.onPointerDown(e));
    options.canvas.addEventListener("pointermove", (e) => this.onPointerMove(e));
    options.canvas.addEventListener("pointerup", (e) => this.onPointerUp(e));
    options.canvas.addEventListener("pointercancel", (e) => this.onPointerUp(e));
    options.host.onVisibility((visible) => {
      this.visible = visible;
      if (visible) this.schedule(0);
    });
    window.addEventListener("resize", () => this.resize());
    this.resize();
  }

  private setScale(size: number): void {
    this.size = Number.isFinite(size) ? Math.min(Math.max(size, MIN_SIZE), MAX_SIZE) : 1;
    this.pxPerMeter = PX_PER_METER * this.size;
  }

  /** The user changed her size: the screen is now more or fewer meters wide, so everything is placed again. */
  private setSize(size: number): void {
    this.setScale(size);
    this.subtitles.rescale(this.pxPerMeter);
    this.lastShapes = null; // publish the new clickable area even if the change is small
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

  /** The floor this window offers her, in CSS pixels. */
  get floor(): Floor {
    const { hideInset, peekInset } = edgeInsets(
      LEFT_MARGIN_PX,
      HALF_BODY_PX * this.size,
      SLIVER_PX * this.size,
      PEEK_PX * this.size,
    );
    return floorFor(this.width, LEFT_MARGIN_PX, RIGHT_MARGIN_PX, hideInset, peekInset);
  }

  /** Asks the engine where she is. Until it answers (or when there is no engine) she stands at the right end. */
  async attachToEngine(): Promise<void> {
    await this.windowSized;
    this.surfaces = await this.options.host.getSurfaces();
    const view = await this.options.host.engineAttach(this.floor);
    if (view) {
      this.body.attach(view, performance.now());
      this.options.host.log(`attached: ${view.activity} at engine time ${view.nowMs} ms`);
    }
    this.placed = true;
    this.placeCharacter();
  }

  /**
   * Puts her on the floor, feet just above the taskbar line (y grows upward in the scene). Used for the first
   * placement and after a resize, where hair and cloth must restart from the new place. Walking moves her
   * every frame without this, so hair trails behind her naturally.
   */
  private placeCharacter(): void {
    const character = this.character;
    if (!character) return;
    const pose = this.body.pose(performance.now());
    const x = pose?.x ?? this.floor.maxX;
    character.root.position.set(x / this.pxPerMeter, this.floorMargin / this.pxPerMeter, 0);
    this.lastX = x;
    character.root.updateMatrixWorld(true);
    // Hair and cloth remember where they were; after a jump they must start from the new place.
    character.resetPhysics();
  }

  /** Where she is while the user holds her (or has just let go and the engine has not answered yet). */
  private heldPlacement(): Placement {
    return { x: this.heldAt.x, y: this.heldAt.y, walking: false, direction: 0, held: true, perched: false };
  }

  /** Turns the engine's pose into where to draw her this frame. */
  private placementFrom(pose: Pose, dt: number): Placement {
    const hidden = pose.mode === "hidden";
    let x = pose.x;
    if (hidden) {
      // Start the slide from wherever she is now, so hiding and peeking move rather than jump.
      if (!this.wasHidden) this.slideX.value = (this.character?.root.position.x ?? 0) * this.pxPerMeter;
      x = this.slideX.step(pose.x, dt, 7);
    } else {
      this.slideX.value = x;
    }
    this.wasHidden = hidden;
    if (pose.mode === "held") return this.heldPlacement();
    this.heldAt = { x: pose.x, y: pose.y };
    if (pose.mode === "perched" && pose.perch) {
      // Ride the window: its current left edge plus the distance she sits from it. The engine decides when she
      // falls off (window gone or covered); until then she simply goes where the window goes.
      const window = this.surfaces.find((p) => p.id === pose.perch?.windowId);
      if (window) {
        const x = Math.min(Math.max(window.left + pose.perch.relX, window.left), window.right);
        return { x, y: window.y, walking: false, direction: 0, held: false, perched: true };
      }
      return { x: pose.x, y: pose.y, walking: false, direction: 0, held: false, perched: true };
    }
    // A spot saved on a bigger screen is brought back into view.
    const y = Math.min(pose.y, this.maxHeight());
    if (!hidden) x = Math.min(Math.max(x, 0), this.width);
    return { x, y, walking: pose.walking, direction: pose.direction, held: false, perched: false };
  }

  /** The highest her feet can be with her head still on screen. */
  private maxHeight(): number {
    return Math.max(0, this.height - this.floorMargin - TARGET_HEIGHT_M * this.pxPerMeter - 4);
  }

  /** While she hides, tells the engine when the pointer comes near her edge (and when it goes away again). */
  private watchPointerNearHiding(pose: Pose | null): void {
    if (pose?.mode !== "hidden") {
      this.nearTracking = false;
      return;
    }
    if (!this.nearTracking) {
      this.nearTracking = true;
      this.reportedNear = pose.peeking; // what the engine already believes
    }
    // While the user presses on her, leave things as they are: that is about to become a poke or a drag.
    if (this.drag) return;
    const cursor = this.cursor;
    let near = false;
    if (cursor) {
      const edgeDistance = pose.direction > 0 ? cursor.x : this.width - cursor.x;
      // The band of the screen she occupies, which is higher up when she hides above the floor.
      const feet = this.height - this.floorMargin - pose.y;
      const bodyTop = feet - TARGET_HEIGHT_M * this.pxPerMeter - 80;
      const inBand = cursor.y >= bodyTop && (pose.y <= 0 || cursor.y <= feet + 80);
      const limit = this.reportedNear ? NEAR_EDGE_LEAVE_PX : NEAR_EDGE_ENTER_PX;
      near = inBand && edgeDistance < limit;
    }
    if (near !== this.reportedNear) {
      this.reportedNear = near;
      this.options.host.bodyEvent({ type: "pointerNear", near });
    }
  }

  private onPointerDown(e: PointerEvent): void {
    const character = this.character;
    if (e.button !== 0 || !character || !this.placed) return;
    const feet = this.toScreen(character.root.position);
    this.drag = { offsetX: e.clientX - feet.x, offsetY: e.clientY - feet.y, active: false, startX: e.clientX, startY: e.clientY };
    try {
      this.options.canvas.setPointerCapture(e.pointerId);
    } catch {
      // Capture is a convenience (the window stays interactive while a button is down anyway).
    }
  }

  private onPointerMove(e: PointerEvent): void {
    const drag = this.drag;
    if (!drag) return;
    if (!drag.active) {
      if (Math.hypot(e.clientX - drag.startX, e.clientY - drag.startY) < DRAG_THRESHOLD_PX) return;
      drag.active = true;
      this.clicks.reset();
      const x = (this.character?.root.position.x ?? 0) * this.pxPerMeter;
      this.options.host.bodyEvent({ type: "grab", x });
    }
    const feetX = e.clientX - drag.offsetX;
    const feetY = e.clientY - drag.offsetY;
    this.heldAt = {
      x: Math.min(Math.max(feetX, 0), this.width),
      // Height of her feet above the floor line; keep her head on screen and her feet at or above the floor.
      y: Math.min(Math.max(this.height - feetY - this.floorMargin, 0), this.maxHeight()),
    };
  }

  private onPointerUp(e: PointerEvent): void {
    const drag = this.drag;
    if (!drag) return;
    this.drag = null;
    try {
      this.options.canvas.releasePointerCapture(e.pointerId);
    } catch {
      // Already released.
    }
    if (drag.active) this.options.host.bodyEvent({ type: "drop", x: this.heldAt.x, y: this.heldAt.y });
    else if (this.clicks.click(e.timeStamp, e.clientX, e.clientY)) this.options.host.openChat();
    else this.options.host.bodyEvent({ type: "poke" });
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
    this.camera.right = this.width / this.pxPerMeter;
    this.camera.top = this.height / this.pxPerMeter;
    this.camera.bottom = 0;
    this.camera.updateProjectionMatrix();
    if (this.width > LEFT_MARGIN_PX + RIGHT_MARGIN_PX + 100) this.markWindowSized();
    this.placeCharacter();
    // A different width means a different floor; the engine moves her inside it if needed.
    if (this.body.attached) void this.attachToEngine();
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

    character.root.visible = this.placed;
    const dt = Math.min((now - this.lastFrameMs) / 1000, 0.5);
    this.lastFrameMs = now;
    const time = (now - this.startMs) / 1000;

    // Where is she? Normally the engine says (a directive, worked out against its clock). While the user holds her,
    // the pointer decides. Hiding slides smoothly between "hidden" and "peeking".
    const pose = this.body.pose(now);
    const placed = this.drag?.active ? this.heldPlacement() : pose ? this.placementFrom(pose, dt) : null;
    let walking = false;
    let direction = 0;
    let dangling = false;
    // Sitting is eased in and out, so she settles onto the edge rather than snapping down to it.
    const sit = this.sit.step(placed?.perched ? 1 : 0, dt, 10);
    // Resting on the floor (sitting or asleep) and reactions come from the engine's pose, but not while the user
    // holds her: then she just dangles.
    const settled = !this.drag?.active && pose?.mode === "free" ? pose.settle : null;
    const floorSit = this.floorSit.step(settled ? 1 : 0, dt, 6);
    const slump = this.slump.step(settled === "sleep" ? 1 : 0, dt, 3);
    const emote = !this.drag?.active && pose?.react ? emoteFor(pose.react.kind, pose.react.elapsedMs, pose.react.durationMs) : NEUTRAL;
    if (placed) {
      const meters = placed.x / this.pxPerMeter;
      if (this.lastX !== null) this.walkDistanceM += Math.abs(placed.x - this.lastX) / this.pxPerMeter;
      this.lastX = placed.x;
      character.root.position.x = meters;
      character.root.position.y =
        (this.floorMargin + placed.y) / this.pxPerMeter - character.seatOffsetM * Math.max(sit, floorSit) + emote.bob;
      walking = placed.walking;
      direction = placed.direction;
      dangling = placed.held;
    }
    const blend = this.walkBlend.step(walking ? 1 : 0, dt, 8);
    const yaw = this.turn.step(direction * WALK_TURN, dt, 6);
    character.root.rotation.y = yaw;
    this.watchPointerNearHiding(pose);

    // Where is her head on screen, and how far is the pointer?
    const headWorld = character.headPosition(new THREE.Vector3());
    const head = this.toScreen(headWorld);
    const distance = this.cursor ? Math.hypot(this.cursor.x - head.x, this.cursor.y - head.y) : Infinity;

    const near = distance < NEAR_PX;
    this.tier = this.governor.update(now, { hidden: !this.visible, engaged: near || this.mouth.speaking(now) });
    const rates = PRESETS[this.options.quality].fps;
    let fps = rates[this.tier];
    if (fps === 0) return; // suspended: stop drawing; the visibility event restarts the loop

    // Small movements of her own, only while she is on her feet and nothing else wants her body.
    const free =
      this.placed && !this.drag && pose?.mode === "free" && !walking && !settled && !pose.react && this.subtitles.text === null;
    for (const slot of CLIP_SLOTS) {
      if (slot in IDLE_SECONDS) this.idle.setClipSeconds(slot as IdleSlot, character.clipSeconds(slot));
    }
    let idle = this.idle.update(dt, { free, engaged: near });
    const gesture = free ? this.idle.gesture : null;
    const clips = this.clipBlender.update(
      dt,
      wantedClip(
        {
          held: dangling,
          perched: placed?.perched ?? false,
          otherPose: walking || !!settled || pose?.mode === "hidden" || !this.placed,
          react: pose?.react ?? null,
          gesture,
        },
        (slot) => character.clipSeconds(slot) !== null,
      ),
    );
    const preview = this.options.idlePreview;
    if (preview && `idle.${preview}` in IDLE_SECONDS) {
      const slot = `idle.${preview}` as IdleSlot;
      // Looking around passes through the middle half way, so it is shown while turned.
      idle = gesturePose(slot, slot === "idle.look_around" ? 1.3 : IDLE_SECONDS[slot] / 2, 1);
    }
    // A gesture at a sleepy frame rate would look like a slide show.
    if (this.idle.current || clips.length > 0) fps = Math.max(fps, rates.IDLE);

    // Patting: the pointer rubbing over her head. Only while she is on her feet or sitting, and nobody holds her.
    const pattable = this.placed && !this.drag && (pose?.mode === "free" || pose?.mode === "perched");
    if (this.pats.update(now, this.cursor, distance < PAT_RADIUS_PX * this.size, pattable)) {
      this.options.host.bodyEvent({ type: "pat" });
    }

    this.subtitles.update(now, dt, head, { width: this.width, height: this.height });

    const target = gazeToward(head, this.cursor);
    // The body has turned; the head only needs to cover what is left of the way to the pointer.
    target.yaw = THREE.MathUtils.clamp(target.yaw - yaw, -1.2, 1.2);
    this.lookTarget.set(
      (this.cursor?.x ?? head.x) / this.pxPerMeter,
      (this.height - (this.cursor?.y ?? head.y)) / this.pxPerMeter,
      headWorld.z + 2.5, // 2.5 m in front of her, so her eyes converge gently
    );
    character.update({
      dt,
      time,
      // Asleep she stops following the pointer, and her eyes are shut.
      gaze: {
        yaw: this.yaw.step(target.yaw, dt, 9) * (1 - slump) * (1 - idle.attention),
        pitch: this.pitch.step(target.pitch, dt, 9) * (1 - slump) * (1 - idle.attention),
      },
      mouth: this.mouth.open(now),
      blink: Math.max(this.blink.update(dt), slump, idle.eyesClosed),
      breath: breathing(time),
      lookTarget: this.lookTarget,
      // Held, she dangles: the legs sway slowly instead of walking.
      walk: dangling ? { blend: 0.3, phase: time * 4 } : { blend, phase: walkPhase(this.walkDistanceM) },
      sit,
      floorSit,
      slump,
      emote,
      idle,
      clips,
    });

    this.renderer.render(this.scene, this.camera);
    if (!this.firstFrameDone) {
      this.firstFrameDone = true;
      this.options.host.ready();
    }

    if (this.placed) this.publishHitShapes(now, character);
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
      r: s.radius * this.pxPerMeter,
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
    // The window edges she may sit on (the uncovered stretches), in orange.
    ctx.strokeStyle = "rgba(255, 150, 0, 0.95)";
    ctx.lineWidth = 4;
    for (const perch of this.surfaces) {
      const edgeY = this.height - this.floorMargin - perch.y;
      for (const [from, to] of perch.visible) {
        ctx.beginPath();
        ctx.moveTo(from, edgeY);
        ctx.lineTo(to, edgeY);
        ctx.stroke();
      }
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
