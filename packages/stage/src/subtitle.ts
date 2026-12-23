// Speech bubbles: what she says, shown in a bubble beside her head.
//
// The pure parts (wrapping, timing, where to put the box) are separate from the drawing so they can be tested without
// a browser. The drawing is a canvas texture on a flat plane in the Stage's scene, so it is part of the scene (no page
// elements to click on, ADR-0019). It uses a canvas texture and not SDF text meshes for now: simpler, crisp enough at
// this size, and replaceable later without touching the rest.

import * as THREE from "three";

/** Breaks `text` into lines no wider than `maxWidth`, using `measure` for the width of a piece of text. */
export function wrapText(text: string, maxWidth: number, measure: (s: string) => number): string[] {
  const lines: string[] = [];
  let line = "";
  for (const word of text.split(/\s+/).filter(Boolean)) {
    const candidate = line ? `${line} ${word}` : word;
    if (line && measure(candidate) > maxWidth) {
      lines.push(line);
      line = word;
    } else {
      line = candidate;
    }
  }
  if (line) lines.push(line);
  return lines;
}

const FADE_IN_MS = 150;
const FADE_OUT_MS = 450;

/** How visible the subtitle is, 0 to 1, `elapsedMs` after it appeared and lasting `durationMs`. */
export function subtitleAlpha(elapsedMs: number, durationMs: number): number {
  if (elapsedMs < 0 || elapsedMs >= durationMs) return 0;
  const fadeOut = Math.min(FADE_OUT_MS, durationMs / 2);
  const inn = Math.min(1, elapsedMs / FADE_IN_MS);
  const out = Math.min(1, (durationMs - elapsedMs) / fadeOut);
  return Math.min(inn, out);
}

export interface Box {
  width: number;
  height: number;
}

/** Which side of her the bubble is on. "above" is for a Stage too narrow to fit it beside her. */
export type BubbleSide = "left" | "right" | "above";

/**
 * Where the bubble's box goes, as its top-left corner in Stage pixels (y down): beside her head, `gap` away, on the
 * side with room (staying on `previous` while that still fits, so it does not flip back and forth). The tail is part
 * of the box. Always kept inside the Stage with a margin.
 */
export function placeBubble(
  head: { x: number; y: number },
  box: Box,
  stage: Box,
  options: { gap: number; margin: number },
  previous: BubbleSide | null = null,
): { x: number; y: number; side: BubbleSide } {
  const { gap, margin } = options;
  const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));
  const roomRight = stage.width - margin - (head.x + gap);
  const roomLeft = head.x - gap - margin;
  const fits = (side: BubbleSide) => (side === "right" ? roomRight : roomLeft) >= box.width;
  let side: BubbleSide;
  if (previous && previous !== "above" && fits(previous)) side = previous;
  else if (roomRight >= roomLeft && fits("right")) side = "right";
  else if (fits("left")) side = "left";
  else side = fits("right") ? "right" : "above";

  const x = side === "right" ? head.x + gap : side === "left" ? head.x - gap - box.width : head.x - box.width / 2;
  // Beside her, a little higher than the middle of her head.
  const y = side === "above" ? head.y - gap - box.height : head.y - box.height * 0.65;
  return {
    x: clamp(x, margin, Math.max(margin, stage.width - margin - box.width)),
    y: clamp(y, margin, Math.max(margin, stage.height - margin - box.height)),
    side,
  };
}

const FONT_PX = 22;
const LINE_HEIGHT = 28;
const MAX_TEXT_WIDTH = 300;
const PAD = 14;
/** The little pointer toward her, and the room around the bubble for its shadow. */
const TAIL = 12;
const SHADOW = 8;
const FONT = `600 ${FONT_PX}px "Segoe UI", system-ui, -apple-system, sans-serif`;
/** From the head bone (near the middle of the head) to the tip of the tail. */
const GAP_PX = 48;
const MARGIN_PX = 12;

/** The subtitle in the scene. Create one, call `show` when she speaks and `update` every frame. */
export class SubtitleView {
  private readonly mesh: THREE.Mesh;
  private readonly material: THREE.MeshBasicMaterial;
  private texture: THREE.CanvasTexture | null = null;
  private box: Box = { width: 0, height: 0 };
  private startedMs = 0;
  private durationMs = 0;
  private lines: string[] = [];
  private side: BubbleSide | null = null;
  /** Where the box is now, eased toward where it should be. */
  private pos: { x: number; y: number } | null = null;

  /** `pxPerMeter` is the Stage's current scale; the bubble stays the same size on screen whatever it is. */
  constructor(
    scene: THREE.Scene,
    private pxPerMeter: number,
  ) {
    this.material = new THREE.MeshBasicMaterial({ transparent: true, depthTest: false, depthWrite: false });
    this.mesh = new THREE.Mesh(new THREE.PlaneGeometry(1, 1), this.material);
    this.mesh.renderOrder = 1000;
    this.mesh.visible = false;
    scene.add(this.mesh);
  }

  /** What is being said right now, or null (for tests and debugging). */
  get text(): string | null {
    return this.mesh.visible ? ((this.mesh.userData.text as string | undefined) ?? null) : null;
  }

  show(text: string, durationMs: number, nowMs: number): void {
    const ctx = document.createElement("canvas").getContext("2d");
    if (!ctx) return;
    ctx.font = FONT;
    this.lines = wrapText(text, MAX_TEXT_WIDTH, (s) => ctx.measureText(s).width);
    const textWidth = Math.max(...this.lines.map((l) => ctx.measureText(l).width));
    // The tail strip is reserved on both sides, so the box keeps its size whichever way the bubble points.
    this.box = {
      width: Math.ceil(textWidth) + PAD * 2 + (TAIL + SHADOW) * 2,
      height: this.lines.length * LINE_HEIGHT + PAD * 2 + SHADOW * 2,
    };
    this.side = null; // chosen, and drawn, at the next update
    this.fit();
    this.mesh.userData.text = text;
    this.startedMs = nowMs;
    this.durationMs = durationMs;
    this.pos = null; // appear at the right place at once, then follow
    this.mesh.visible = true;
  }

  /** The Stage was rescaled (her size changed). */
  rescale(pxPerMeter: number): void {
    this.pxPerMeter = pxPerMeter;
    this.fit();
  }

  private fit(): void {
    this.mesh.scale.set(this.box.width / this.pxPerMeter, this.box.height / this.pxPerMeter, 1);
  }

  /** Draws the bubble for the side it is on: rounded, opaque (it never samples the desktop), with a tail to her. */
  private draw(side: BubbleSide): void {
    const canvas = document.createElement("canvas");
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    const scale = Math.min(2, window.devicePixelRatio || 1);
    canvas.width = Math.ceil(this.box.width * scale);
    canvas.height = Math.ceil(this.box.height * scale);
    ctx.scale(scale, scale);
    const left = SHADOW + TAIL;
    const top = SHADOW;
    const width = this.box.width - left * 2;
    const height = this.box.height - SHADOW * 2;
    const tailY = top + height * 0.65;

    ctx.fillStyle = "#fff8ee";
    ctx.shadowColor = "rgba(0,0,0,0.35)";
    ctx.shadowBlur = 6;
    ctx.beginPath();
    ctx.roundRect(left, top, width, height, 16);
    if (side !== "above") {
      // On her right the tail points left, and the other way round.
      const edge = side === "right" ? left : left + width;
      const tip = side === "right" ? edge - TAIL : edge + TAIL;
      ctx.moveTo(edge, tailY - 9);
      ctx.lineTo(tip, tailY);
      ctx.lineTo(edge, tailY + 9);
    }
    ctx.fill();

    ctx.shadowColor = "transparent";
    ctx.font = FONT;
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillStyle = "#2a2233";
    this.lines.forEach((line, i) => ctx.fillText(line, this.box.width / 2, top + PAD + LINE_HEIGHT * (i + 0.5)));

    this.texture?.dispose();
    this.texture = new THREE.CanvasTexture(canvas);
    this.texture.colorSpace = THREE.SRGBColorSpace;
    this.material.map = this.texture;
    this.material.needsUpdate = true;
  }

  /** Call every frame with her head's screen position (Stage pixels, y down). */
  update(nowMs: number, dt: number, head: { x: number; y: number }, stage: Box): void {
    if (!this.mesh.visible) return;
    const alpha = subtitleAlpha(nowMs - this.startedMs, this.durationMs);
    if (alpha <= 0 && nowMs - this.startedMs >= this.durationMs) {
      this.mesh.visible = false;
      return;
    }
    this.material.opacity = alpha;
    // The box carries SHADOW of empty room around the tail, so it may come that much closer.
    const target = placeBubble(head, this.box, stage, { gap: GAP_PX - SHADOW, margin: MARGIN_PX }, this.side);
    if (target.side !== this.side) {
      this.side = target.side;
      this.draw(target.side);
      this.pos = null; // it jumps across rather than sliding over her face
    }
    if (!this.pos) {
      this.pos = target;
    } else {
      // Spring-like follow: close most of the distance each fraction of a second, so she walks and the words trail.
      const k = 1 - Math.exp(-dt * 12);
      this.pos = { x: this.pos.x + (target.x - this.pos.x) * k, y: this.pos.y + (target.y - this.pos.y) * k };
    }
    this.mesh.position.set(
      (this.pos.x + this.box.width / 2) / this.pxPerMeter,
      (stage.height - this.pos.y - this.box.height / 2) / this.pxPerMeter,
      5,
    );
  }
}
