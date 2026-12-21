// Subtitles: what she says, shown as text near her head.
//
// The pure parts (wrapping, timing, where to put the box) are separate from the drawing so they can be tested without
// a browser. The drawing is a canvas texture on a flat plane in the Stage's scene, so it is part of the scene (no page
// elements to click on, ADR-0019). It uses a canvas texture and not SDF text meshes for now: simpler, crisp enough at
// this size, and replaceable later without touching the rest.

import * as THREE from "three";
import { PX_PER_METER } from "./stage";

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

/**
 * Where the box goes, as its top-left corner in Stage pixels (y down). Centered above her head, with a small gap; if
 * there is no room above it goes below her head instead; always kept inside the Stage with a margin.
 */
export function placeSubtitle(
  head: { x: number; y: number },
  box: Box,
  stage: Box,
  options: { gap: number; margin: number },
): { x: number; y: number } {
  const { gap, margin } = options;
  let y = head.y - gap - box.height;
  if (y < margin) y = head.y + gap;
  const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));
  return {
    x: clamp(head.x - box.width / 2, margin, Math.max(margin, stage.width - margin - box.width)),
    y: clamp(y, margin, Math.max(margin, stage.height - margin - box.height)),
  };
}

const FONT_PX = 22;
const LINE_HEIGHT = 28;
const MAX_TEXT_WIDTH = 320;
const PAD = 12;
const FONT = `600 ${FONT_PX}px "Segoe UI", system-ui, -apple-system, sans-serif`;
/// How far above the head bone the subtitle sits (the head bone is near the middle of the head).
const GAP_PX = 70;
const MARGIN_PX = 12;

/** The subtitle in the scene. Create one, call `show` when she speaks and `update` every frame. */
export class SubtitleView {
  private readonly mesh: THREE.Mesh;
  private readonly material: THREE.MeshBasicMaterial;
  private texture: THREE.CanvasTexture | null = null;
  private box: Box = { width: 0, height: 0 };
  private startedMs = 0;
  private durationMs = 0;
  /** Where the box is now, eased toward where it should be. */
  private pos: { x: number; y: number } | null = null;

  constructor(scene: THREE.Scene) {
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
    const canvas = document.createElement("canvas");
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.font = FONT;
    const lines = wrapText(text, MAX_TEXT_WIDTH, (s) => ctx.measureText(s).width);
    const textWidth = Math.max(...lines.map((l) => ctx.measureText(l).width));
    const scale = Math.min(2, window.devicePixelRatio || 1);
    this.box = { width: Math.ceil(textWidth) + PAD * 2, height: lines.length * LINE_HEIGHT + PAD * 2 };
    canvas.width = Math.ceil(this.box.width * scale);
    canvas.height = Math.ceil(this.box.height * scale);
    ctx.scale(scale, scale);
    ctx.font = FONT;
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.lineJoin = "round";
    // A strong outline and a soft shadow keep the text readable on any desktop (it never samples the desktop).
    ctx.shadowColor = "rgba(0,0,0,0.55)";
    ctx.shadowBlur = 6;
    ctx.lineWidth = 5;
    ctx.strokeStyle = "rgba(20,16,32,0.95)";
    ctx.fillStyle = "#fff8ee";
    lines.forEach((line, i) => {
      const y = PAD + LINE_HEIGHT * (i + 0.5);
      ctx.strokeText(line, this.box.width / 2, y);
      ctx.fillText(line, this.box.width / 2, y);
    });

    this.texture?.dispose();
    this.texture = new THREE.CanvasTexture(canvas);
    this.texture.colorSpace = THREE.SRGBColorSpace;
    this.material.map = this.texture;
    this.material.needsUpdate = true;
    this.mesh.scale.set(this.box.width / PX_PER_METER, this.box.height / PX_PER_METER, 1);
    this.mesh.userData.text = text;
    this.startedMs = nowMs;
    this.durationMs = durationMs;
    this.pos = null; // appear at the right place at once, then follow
    this.mesh.visible = true;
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
    const target = placeSubtitle(head, this.box, stage, { gap: GAP_PX, margin: MARGIN_PX });
    if (!this.pos) {
      this.pos = target;
    } else {
      // Spring-like follow: close most of the distance each fraction of a second, so she walks and the words trail.
      const k = 1 - Math.exp(-dt * 12);
      this.pos = { x: this.pos.x + (target.x - this.pos.x) * k, y: this.pos.y + (target.y - this.pos.y) * k };
    }
    this.mesh.position.set(
      (this.pos.x + this.box.width / 2) / PX_PER_METER,
      (stage.height - this.pos.y - this.box.height / 2) / PX_PER_METER,
      5,
    );
  }
}
