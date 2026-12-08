// Phaser maths, a port of crates/pult-core/src/phaser.rs. The editor uses it
// to draw the curve and to preview the spread across the group without
// waiting for the engine. Keep the two in step.

import type { Curve, FixtureId, Phaser, PhaserStep } from './types';
import { mainOf } from './fixtureId';

const INTENSITY = new Set(['Dimmer']);
export const isIntensity = (a: string) => INTENSITY.has(a);

/** Attributes the phaser drives, in first-seen order. */
export function attributes(p: Phaser): string[] {
  return [...new Set(p.steps.flatMap((s) => Object.keys(s.values)))];
}

const len = (s: PhaserStep) => Math.max(0, s.length ?? 1);

/** Start of every step in the cycle (0..1). */
export function stepStarts(p: Phaser): number[] {
  const total = p.steps.reduce((a, s) => a + len(s), 0);
  let acc = 0;
  return p.steps.map((s, i) => {
    const start = total > 0 ? acc / total : i / p.steps.length;
    acc += len(s);
    return start;
  });
}

/**
 * When each step runs (starts, durations; 0..1), Width applied, MA3 style:
 * Width is how long a step lasts, so narrower steps follow on sooner and
 * the motion finishes early in the cycle. Port of phaser.rs timeline().
 */
export function timeline(p: Phaser): [number[], number[]] {
  const st = stepStarts(p), n = st.length, s: number[] = [], d: number[] = [];
  let at = 0;
  p.steps.forEach((step, i) => {
    const len = (i + 1 < n ? st[i + 1] : 1) - st[i];
    const w = clamp01(step.width ?? p.width ?? 1);
    s.push(at); d.push(len * w); at += len * w;
  });
  return [s, d];
}

/** Lengths that put the steps at the given starts (0..1, ascending, first 0). */
export function lengthsFromStarts(starts: number[]): number[] {
  return starts.map((s, i) => Math.max(0.001, (i + 1 < starts.length ? starts[i + 1] : 1) - s) * starts.length);
}

/**
 * A line's spread slot for a unit: the line's own (MAtricks / selection
 * grid when the phaser was applied; a cell uses its fixture's), else the
 * phaser's Blocks and Wings over the units in order.
 */
export function lineSlot(p: Phaser, spread: Record<string, [number, number]> | undefined, id: FixtureId, index: number, count: number): [number, number] {
  const own = spread?.[String(id)] ?? spread?.[String(mainOf(id))];
  return own ?? spreadSlot(p, index, count);
}

/** (slot, slots) after Blocks and Wings; equal slots share a phase. */
export function spreadSlot(p: Phaser, index: number, count: number): [number, number] {
  const blocks = Math.max(1, p.blocks ?? 0);
  let i = Math.floor(index / blocks);
  let n = Math.ceil(count / blocks);
  const wings = Math.max(1, p.wings ?? 0);
  if (wings > 1 && n > 0) {
    const part = Math.ceil(n / wings);
    const wing = Math.floor(i / part);
    const k = i % part;
    i = wing % 2 === 1 ? part - 1 - k : k;
    n = part;
  }
  return [i, n];
}

const mod1 = (x: number) => ((x % 1) + 1) % 1;

/** Cycle position 0..1 of fixture `index` of `count` at `t` seconds. */
export function cyclePosition(p: Phaser, t: number, speed: number, index: number, count: number): number {
  const [i, n] = spreadSlot(p, index, count);
  return slotPosition(p, t, speed, i, n);
}

/** Cycle position 0..1 of a fixture in spread slot `i` of `n` at `t` seconds. */
export function slotPosition(p: Phaser, t: number, speed: number, i: number, n: number): number {
  const from = p.phase_from ?? 0, to = p.phase_to ?? 0;
  const spread = n === 0 ? 0 : ((to - from) * i) / n;
  return mod1((t * p.bpm) / 60 * speed + (from + spread) / 360);
}

const ease = (c: Curve | undefined, u: number) => (c === 'linear' ? u : (1 - Math.cos(Math.PI * u)) / 2);

/** Value of `attr` at cycle position `x`, Size applied; undefined if no step sets it. */
export function value(p: Phaser, attr: string, x: number): number | undefined {
  const n = p.steps.length;
  const first = p.steps.find((s) => s.values[attr] !== undefined)?.values[attr];
  if (first === undefined) return undefined;
  let last = first;
  const vals = p.steps.map((s) => (last = s.values[attr] ?? last));

  x = mod1(x);
  const [starts, durs] = timeline(p);
  // After the last step (widths below 100 %): intensity off, others rest at step 1.
  if (x >= starts[n - 1] + durs[n - 1]) return sized(p, attr, vals, isIntensity(attr) ? 0 : vals[0]);
  let i = 0;
  for (let k = 0; k < n; k++) if (starts[k] <= x) i = k;
  const local = durs[i] > 0 ? Math.min(1, (x - starts[i]) / durs[i]) : 0;

  const step = p.steps[i];
  const a = vals[i], b = vals[(i + 1) % n];
  const tr = clamp01(step.transition ?? p.transition ?? 1);
  let v = a;
  if (tr > 0 && local > 1 - tr) {
    const u = (local - (1 - tr)) / tr;
    const next = p.steps[(i + 1) % n];
    v = a + (b - a) * (u < 0.5 ? ease(step.curve_out, u) : ease(next.curve_in, u));
  }
  return sized(p, attr, vals, v);
}

function sized(p: Phaser, attr: string, vals: number[], v: number): number {
  const size = Math.max(0, p.size ?? 1);
  if (size === 1) return v;
  if (isIntensity(attr) || p.mode === 'relative') return v * size;
  const mid = (Math.min(...vals) + Math.max(...vals)) / 2;
  return mid + (v - mid) * size;
}

const clamp01 = (v: number) => Math.max(0, Math.min(1, v));

/** A new two-step wave on one attribute, as the engine's Phaser::wave. */
export function wave(id: number, name: string, attr: string, low: number, high: number): Phaser {
  return {
    id, name, mode: 'absolute', bpm: 60, phase_from: 0, phase_to: 360, width: 1, transition: 1, size: 1, wings: 0, blocks: 0,
    steps: [low, high].map((v) => ({ values: { [attr]: v }, length: 1, curve_in: 'sine', curve_out: 'sine' })),
  };
}
