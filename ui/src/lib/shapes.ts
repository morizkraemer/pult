// MA3 Shapes (mirror of pult-core shape.rs): a phaser linked to a shape
// takes per-step Width / Transition / Accel / Decel from it, except values
// set in the phaser itself (step.own, per-attribute ease, Free handles).

import type { Phaser, PhaserStep, Shape, ShapeStep, Show, StepField } from './types';
import { SINE_EASE, attributes } from './phaser';

/** MA3 curve presets of a shape step: name, accel, decel, transition. */
export const CURVES: { name: string; accel: number; decel: number; transition: number }[] = [
  { name: 'Linear', accel: 0, decel: 0, transition: 1 },
  { name: 'Ease in + out', accel: -1, decel: -1, transition: 1 },
  { name: 'Ease in', accel: -1, decel: 0, transition: 1 },
  { name: 'Ease out', accel: 0, decel: -1, transition: 1 },
  { name: 'Snap', accel: 0, decel: 0, transition: 0 },
  { name: 'Swing', accel: -1, decel: 2, transition: 1 },
];

/** Name of the curve preset a step matches, else "Custom" (MA3). */
export function curveName(s: Pick<ShapeStep, 'accel' | 'decel' | 'transition'>): string {
  const c = CURVES.find((c) => c.accel === s.accel && c.decel === s.decel && (c.transition === 0) === (s.transition === 0));
  return c?.name ?? 'Custom';
}

const clamp = (v: number, a: number, b: number) => Math.max(a, Math.min(b, v));
const owns = (s: PhaserStep, f: StepField) => !!s.own?.includes(f);

/** Writes the shape's values into the steps that don't set them themselves (step i takes shape step i % n). */
export function applyShape(p: Phaser, sh: Shape) {
  if (!sh.steps.length) return;
  // The steps fill the phaser's Measure (MA3 Adaptive Width), unless the shape brings its own.
  const sum = p.steps.reduce((n, _, i) => n + sh.steps[i % sh.steps.length].width, 0);
  const k = p.measure && sh.measure == null && sum > 0 ? p.measure / sum : 1;
  p.steps.forEach((s, i) => {
    const ss = sh.steps[i % sh.steps.length];
    if (!owns(s, 'width')) s.width = Math.max(0, ss.width) * k;
    if (!owns(s, 'transition')) s.transition = clamp(ss.transition, 0, 1);
    if (!owns(s, 'accel')) s.accel = clamp(ss.accel, -1, 2);
    if (!owns(s, 'decel')) s.decel = clamp(ss.decel, -1, 2);
  });
  if (sh.sine) sineEase(p);
}

/** Per-attribute eases that make each attribute a sine through its step values (shape.rs sine_ease). */
function sineEase(p: Phaser) {
  const n = p.steps.length;
  if (n < 3) return;
  for (const a of attributes(p)) {
    const vals = p.steps.map((s) => s.values[a] ?? s.relative?.[a]);
    p.steps.forEach((s, i) => {
      const prev = vals[(i + n - 1) % n], v = vals[i], next = vals[(i + 1) % n];
      if (prev === undefined || v === undefined || next === undefined || owns(s, 'accel') || owns(s, 'decel')) return;
      const e = (v - prev) * (next - v) > 0 ? SINE_EASE : -1;
      s.ease ??= {};
      s.ease[a] ??= [e, e];
    });
  }
}

/** The shape brings its own values (Circle, Sine -50), so a selection is all it needs. */
export const hasValues = (sh: Shape) => sh.steps.some((s) => Object.keys(s.values ?? s.relative ?? {}).length > 0);

/**
 * True if `p` can take a shape's steps next to what it already moves. Pult's
 * phaser has one step row for all its attributes, so a jump, an uneven step
 * or fewer steps than it has would bend the attributes already in it.
 */
export function joins(p: Phaser, sh: Shape, attrs: string[]): boolean {
  if (!attributes(p).some((a) => !attrs.includes(a))) return true;
  const plain = (list: { width?: number | null; transition?: number | null }[]) =>
    list.every((s) => (s.transition ?? p.transition ?? 1) === 1 && (s.width ?? p.width ?? 1) === (list[0].width ?? p.width ?? 1));
  return sh.steps.length >= p.steps.length && plain(p.steps) && plain(sh.steps);
}

/**
 * MA3: calling a shape links it and replaces hand-set curves; optional parts
 * are copied in. `attrs` = what the shape is called on; the other attributes
 * keep their Accel / Decel and handles.
 */
export function linkShape(p: Phaser, sh: Shape, attrs = attributes(p)) {
  p.shape = sh.id;
  const others = attributes(p).filter((a) => !attrs.includes(a));
  const keep = <T>(m: Record<string, T> | undefined) => {
    const e = Object.entries(m ?? {}).filter(([a]) => others.includes(a));
    return e.length ? Object.fromEntries(e) : undefined;
  };
  p.steps.forEach((s, i) => {
    const own = sh.steps[i % sh.steps.length]?.ease;
    const ease = { ...Object.fromEntries(others.map((a) => [a, s.ease?.[a] ?? [s.accel ?? -1, s.decel ?? -1]])), ...own } as NonNullable<PhaserStep['ease']>;
    const free = keep(s.free), rel = keep(s.free_rel);
    delete s.own; delete s.ease; delete s.free; delete s.free_rel;
    if (Object.keys(ease).length) s.ease = ease;
    if (free) s.free = free;
    if (rel) s.free_rel = rel;
  });
  if (sh.bpm != null) p.bpm = sh.bpm;
  if (sh.phase) [p.phase_from, p.phase_to] = sh.phase;
  if (sh.measure != null) p.measure = sh.measure;
  if (sh.nshot != null) p.nshot = sh.nshot;
  if (sh.direction) p.direction = sh.direction;
  applyShape(p, sh);
}

/** Back to the shape: drops what was set here (MA3 Reset to shape). */
export function resetToShape(p: Phaser, sh: Shape) {
  for (const s of p.steps) { delete s.own; delete s.ease; delete s.free; delete s.free_rel; }
  applyShape(p, sh);
}

/** Unlinks; the steps keep their values. */
export function unlinkShape(p: Phaser) {
  delete p.shape;
  for (const s of p.steps) delete s.own;
}

/** A shape from a phaser's steps (MA3 Store Shape). */
export function shapeFrom(p: Phaser, id: number, name: string): Shape {
  return {
    id, name,
    steps: p.steps.map((s) => ({ width: s.width ?? p.width ?? 1, transition: s.transition ?? p.transition ?? 1, accel: s.accel ?? -1, decel: s.decel ?? -1 })),
  };
}

/** A new shape with nothing drawn yet: two plain steps. */
export function emptyShape(id: number): Shape {
  const step = () => ({ width: 1, transition: 1, accel: -1, decel: -1 });
  return { id, name: `Shape ${id}`, steps: [step(), step()] };
}

export const shapeOf = (show: Show | null | undefined, id: number | null | undefined) =>
  id == null ? undefined : show?.shapes?.find((s) => s.id === id);

export function freeShapeId(show: Show | null | undefined): number {
  let n = 1;
  while (show?.shapes?.some((s) => s.id === n)) n++;
  return n;
}

/**
 * After a change to a linked phaser: steps whose Width / Transition /
 * Accel / Decel changed by hand keep them as their own (so the shape no
 * longer overrides them).
 */
export function markOwn(prev: Phaser, next: Phaser) {
  if (next.shape == null || prev.shape !== next.shape || prev.steps.length !== next.steps.length) return;
  next.steps.forEach((s, i) => {
    const o = prev.steps[i];
    const changed: StepField[] = [];
    if ((s.width ?? null) !== (o.width ?? null)) changed.push('width');
    if ((s.transition ?? null) !== (o.transition ?? null)) changed.push('transition');
    if (s.accel !== o.accel) changed.push('accel');
    if (s.decel !== o.decel) changed.push('decel');
    if (changed.length) s.own = [...new Set([...(s.own ?? []), ...changed])];
  });
}

/** True if step `i`'s `f` comes from the linked shape (shown ‹grey›). */
export const inherited = (p: Phaser, i: number, f: StepField) => p.shape != null && !owns(p.steps[i], f);
