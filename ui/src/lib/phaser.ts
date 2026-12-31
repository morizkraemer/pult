// Phaser maths, a port of crates/pult-core/src/phaser.rs. The editor uses it
// to draw the curve and to preview the spread across the group without
// waiting for the engine. Keep the two in step.

import type { CueLine, FixtureId, Phaser, PhaserStep, Preset, Show } from './types';
import { PRESET_POOLS, presetNumber } from './types';
import { mainOf } from './fixtureId';

const INTENSITY = new Set(['Dimmer']);
export const isIntensity = (a: string) => INTENSITY.has(a);

/** Every attribute set in any step (either layer, any level), in first-seen order. */
export function attributes(p: Phaser): string[] {
  return [...new Set(p.steps.flatMap((s) => [
    ...Object.keys(s.values), ...Object.keys(s.relative ?? {}),
    ...Object.values(s.types ?? {}).flatMap((v) => Object.keys(v)),
    ...Object.values(s.fixtures ?? {}).flatMap((v) => Object.keys(v)),
  ]))];
}

const stepHasAbsolute = (s: PhaserStep, attr: string) =>
  s.values[attr] !== undefined || Object.values(s.types ?? {}).some((v) => v[attr] !== undefined) || Object.values(s.fixtures ?? {}).some((v) => v[attr] !== undefined);

/** True if `p` has absolute values for `attr` in any step, fixed or moving (phaser.rs has_absolute). */
export function hasAbsolute(p: Phaser, attr: string): boolean {
  return p.mode !== 'relative' && p.steps.some((s) => stepHasAbsolute(s, attr));
}

/** True if the steps move `attr`'s absolute value (phaser.rs moves_absolute, MA3): set in one step it
 * stays put (fixed), set in more it moves. An intensity in one step still moves when the cycle has a rest. */
export function movesAbsolute(p: Phaser, attr: string): boolean {
  if (p.mode === 'relative') return false;
  const n = p.steps.filter((s) => stepHasAbsolute(s, attr)).length;
  if (n === 0) return false;
  if (n > 1) return true;
  if (!isIntensity(attr)) return false;
  const [starts, durs] = timeline(p, attr);
  const k = starts.length;
  return k > 0 && starts[k - 1] + durs[k - 1] < 1 - 1e-4;
}

/** True if `attr` has a relative layer (relative mode: any value). */
export function movesRelative(p: Phaser, attr: string): boolean {
  return p.steps.some((s) => s.relative?.[attr] !== undefined || (p.mode === 'relative' && s.values[attr] !== undefined));
}

/** A copy without the fixed values (absolute, one step only): what moves (phaser.rs strip_fixed). */
export function stripFixed(p: Phaser): Phaser {
  const fixed = attributes(p).filter((a) => hasAbsolute(p, a) && !movesAbsolute(p, a));
  const drop = (v: Record<string, number> | undefined) => { if (!v) return v; const o = { ...v }; for (const a of fixed) delete o[a]; return o; };
  const level = (m: Record<string, Record<string, number>> | undefined) => {
    if (!m) return m;
    const o: Record<string, Record<string, number>> = {};
    for (const [k, v] of Object.entries(m)) { const d = drop(v)!; if (Object.keys(d).length) o[k] = d; }
    return o;
  };
  return { ...p, steps: p.steps.map((s) => ({ ...s, values: drop(s.values)!, types: level(s.types), fixtures: level(s.fixtures) })) };
}

/** Attributes the steps move (phaser.rs moving). */
export function moving(p: Phaser): string[] {
  return attributes(p).filter((a) => movesAbsolute(p, a) || movesRelative(p, a));
}

/** True if anything moves: a phaser, not a static look. */
export const isMoving = (p: Phaser) => moving(p).length > 0;

/** One unit's own absolute value in a step (MA3 programmer steps), a cell falling back to its fixture's. */
/** A unit's own absolute value: its fixture's, else its fixture type's (`ty`; phaser.rs layer_of_unit). */
function unitOwn(s: PhaserStep, attr: string, unit: FixtureId, ty?: string): number | undefined {
  const f = s.fixtures;
  return f?.[String(unit)]?.[attr] ?? f?.[String(mainOf(unit))]?.[attr] ?? (ty === undefined ? undefined : s.types?.[ty]?.[attr]);
}

/** One layer's value in a step: absolute or relative (a relative-mode phaser keeps `values` relative).
 * With `unit` (and its fixture type `ty`), the unit's own absolute value wins (phaser.rs step_value). */
export function layerOf(p: Phaser, s: PhaserStep, attr: string, rel: boolean, unit?: FixtureId, ty?: string): number | undefined {
  const ownRel = p.mode === 'relative';
  if (!rel && !ownRel && unit !== undefined) {
    const v = unitOwn(s, attr, unit, ty);
    if (v !== undefined) return v;
  }
  if (rel) return s.relative?.[attr] ?? (ownRel ? s.values[attr] : undefined);
  return ownRel ? undefined : s.values[attr];
}

/** A step's value to show for the whole phaser: the shared one, else the first unit's own. */
export function shownOf(p: Phaser, s: PhaserStep, attr: string, rel: boolean): number | undefined {
  const v = layerOf(p, s, attr, rel);
  if (v !== undefined || rel || p.mode === 'relative') return v;
  for (const k of Object.keys(s.fixtures ?? {}).sort((a, b) => parseFloat(a) - parseFloat(b))) {
    const x = s.fixtures![k][attr];
    if (x !== undefined) return x;
  }
  for (const vals of Object.values(s.types ?? {})) if (vals[attr] !== undefined) return vals[attr];
  return undefined;
}

/** Values of `attr` per step for one unit, gaps holding the step before (steps.rs filled). */
export function unitSteps(p: Phaser, attr: string, unit: FixtureId, ty?: string): (number | undefined)[] {
  let last = p.steps.map((s) => layerOf(p, s, attr, false, unit, ty)).find((v) => v !== undefined);
  return p.steps.map((s) => (last = layerOf(p, s, attr, false, unit, ty) ?? last));
}

/** Phase spread (from, to) in degrees for `attr`: its own layer's, else the phaser's. */
export function phaseRange(p: Phaser, attr?: string): [number, number] {
  const l = attr ? p.layers?.[attr] : undefined;
  return [l?.phase_from ?? p.phase_from ?? 0, l?.phase_to ?? p.phase_to ?? 0];
}

/** Step `i`'s width in beats (MA3 Width; 1 = 100 %). */
export function stepWidth(p: Phaser, i: number): number {
  return Math.max(0, p.steps[i]?.width ?? p.width ?? 1);
}

/** Beats in one cycle: Measure, else the widths added. */
export function cycleBeats(p: Phaser): number {
  return Math.max(0, p.measure ?? p.steps.reduce((a, _, i) => a + stepWidth(p, i), 0));
}

/** Cycles per second of `attr` (its own BPM, else the phaser's) at speed multiplier `speed`. */
export function rate(p: Phaser, speed = 1, attr?: string): number {
  const beats = cycleBeats(p);
  const bpm = (attr ? p.layers?.[attr]?.bpm : undefined) ?? p.bpm;
  return beats > 0 ? (Math.max(0, bpm) / 60 / beats) * speed : 0;
}

/** Speed in MA3's units: BPM, Hz (cycles a second) and seconds a cycle. */
export function speedText(p: Phaser, speed = 1): { bpm: string; hz: string; sec: string } {
  const r = rate(p, speed);
  return { bpm: `${+p.bpm.toFixed(1)} BPM`, hz: `${+r.toFixed(2)} Hz`, sec: r > 0 ? `${+(1 / r).toFixed(2)} s` : '∞' };
}

/** A preset's phaser: its content, when anything in it moves (model.rs Preset::phaser). */
export function presetPhaser(p: Preset): Phaser | null {
  let m = movingPresets.get(p);
  if (m === undefined) movingPresets.set(p, (m = isMoving(p.content)));
  return m ? p.content : null;
}
// Kept per preset (never changed in place): pools ask several times per tile.
const movingPresets = new WeakMap<Preset, boolean>();

/** The phaser a line runs: held inline, or in the preset it calls (engine CueLine::phaser). */
export function linePhaser(show: Show, line: CueLine): Phaser | null {
  const c = line.content;
  if ('phaser' in c) return c.phaser;
  if ('preset' in c) { const p = show.presets.find((p) => p.id === c.preset); return p ? presetPhaser(p) : null; }
  return null;
}

const pool = (p: { kind: string }) => PRESET_POOLS.find((x) => x.kind === p.kind)?.pool ?? 21;

/** Presets that hold a phaser, in pool order. */
export function phaserPresets(show: Show) {
  return show.presets.filter((p) => presetPhaser(p)).sort((a, b) => pool(a) - pool(b) || presetNumber(a) - presetNumber(b));
}

/**
 * When each step runs in the cycle (starts, durations; 0..1), MA3 style: a
 * step lasts its Width in beats, steps follow each other, the cycle is
 * Measure beats (else all widths). Port of phaser.rs timeline().
 */
export function timeline(p: Phaser, attr?: string): [number[], number[]] {
  const beats = cycleBeats(p), n = p.steps.length, s: number[] = [], d: number[] = [];
  // An attribute with its own step widths (phaser.rs timeline_of): without
  // a Measure they are scaled to the phaser's cycle, so it keeps its speed.
  const own = attr !== undefined && p.steps.some((st) => st.widths?.[attr] !== undefined);
  const ws = p.steps.map((st, i) => (own ? Math.max(0, st.widths?.[attr!] ?? stepWidth(p, i)) : stepWidth(p, i)));
  const sum = ws.reduce((a, b) => a + b, 0);
  const k = own && p.measure == null && sum > 0 ? beats / sum : 1;
  let at = 0;
  for (let i = 0; i < n; i++) {
    const w = ws[i] * k;
    if (beats > 0) {
      s.push(Math.min(1, at / beats));
      d.push(Math.min(w / beats, Math.max(0, 1 - at / beats)));
    } else { s.push(i / n); d.push(0); }
    at += w;
  }
  return [s, d];
}

/** Start of every step in the cycle (0..1). */
export function stepStarts(p: Phaser, attr?: string): number[] {
  return timeline(p, attr)[0];
}

/**
 * Sets step widths (beats) so the steps start at `starts` (0..1 of the
 * cycle, ascending, first 0). The motion still ends where it did (a rest
 * before the measure ends stays a rest); the cycle keeps its beats.
 */
export function setStarts(p: Phaser, starts: number[], attrs?: string[]) {
  const beats = cycleBeats(p) || p.steps.length;
  const end = motionEnd(p);
  p.steps.forEach((s, i) => {
    const w = Math.max(0.001, ((i + 1 < starts.length ? starts[i + 1] : end) - starts[i]) * beats);
    // MA3 Width per attribute: only `attrs` move, the others keep their timing.
    if (attrs) { s.widths = { ...(s.widths ?? {}) }; for (const a of attrs) s.widths[a] = w; return; }
    s.width = w;
    delete s.widths;
  });
}

/** Where the last step ends in the cycle (1 = the steps fill it). */
export function motionEnd(p: Phaser): number {
  const [s, d] = timeline(p);
  const end = s.length ? s[s.length - 1] + d[d.length - 1] : 1;
  return end > 1 - 1e-4 ? 1 : end;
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
export function slotPosition(p: Phaser, t: number, speed: number, i: number, n: number, attr?: string): number {
  const [from, to] = phaseRange(p, attr);
  const spread = n === 0 ? 0 : ((to - from) * i) / n;
  return place(p, t * rate(p, speed, attr) + (from + spread) / 360);
}

/** Cycle position after Direction, looping (phaser.rs place without NShot). */
export function place(p: Phaser, c: number): number {
  const x = mod1(c);
  if (p.direction === 'backward') return mod1(1 - x);
  if (p.direction === 'alternate') {
    const [starts, durs] = timeline(p);
    const n = starts.length;
    const tr = n ? clamp01(p.steps[n - 1].transition ?? p.transition ?? 1) : 1;
    const span = n ? starts[n - 1] + (durs[n - 1] * (1 - tr)) / 2 : 1;
    return x < 0.5 ? 2 * x * span : (2 - 2 * x) * span;
  }
  return x;
}

/**
 * Cycle position with NShot (phaser.rs place): every unit runs its own N
 * cycles from step 1, delayed by its phase (turns). `shot` = cycles since the
 * phaser started. undefined = done without Stay, the phaser lets go.
 */
export function placeShot(p: Phaser, phase: number, shot: number): number | undefined {
  const n = p.nshot ?? 0, own = shot - mod1(1 - mod1(phase));
  if (own >= n) return p.stay ? place(p, n - 1e-6) : undefined;
  return place(p, Math.max(0, own));
}

/** Cycle position of a unit on a line: its own phase (MA3 Change Phase), else its spread slot.
 * `shot` (cycles since the start) makes NShot count; undefined = NShot is over for this unit. */
export function unitPosition(p: Phaser, line: Pick<CueLine, 'spread' | 'phase'> | undefined, id: FixtureId, index: number, count: number, t: number, speed: number, attr?: string, shot?: number): number | undefined {
  const own = line?.phase?.[String(id)] ?? line?.phase?.[String(mainOf(id))];
  let deg = own;
  if (deg === undefined) {
    const [i, n] = lineSlot(p, line?.spread, id, index, count), [from, to] = phaseRange(p, attr);
    deg = from + (n === 0 ? 0 : ((to - from) * i) / n);
  }
  if (shot !== undefined && (p.nshot ?? 0) > 0) return placeShot(p, deg / 360, shot);
  return place(p, t * rate(p, speed, attr) + deg / 360);
}

/** MA3 Accel / Decel as a Hermite fade 0 → 1 (pult-core phaser::fade). */
export function fade(accel: number, decel: number, u: number): number {
  const m0 = 1 + Math.max(-1, Math.min(2, accel)), m1 = 1 + Math.max(-1, Math.min(2, decel));
  const u2 = u * u, u3 = u2 * u;
  return -2 * u3 + 3 * u2 + m0 * (u3 - 2 * u2 + u) + m1 * (u3 - u2);
}

const clampEase = (e: number) => Math.max(-1, Math.min(2, e));

/** Cubic Hermite a → b with end slopes m0, m1 (phaser.rs hermite). */
export function hermite(a: number, b: number, m0: number, m1: number, u: number): number {
  const u2 = u * u, u3 = u2 * u;
  return (2 * u3 - 3 * u2 + 1) * a + (u3 - 2 * u2 + u) * m0 + (-2 * u3 + 3 * u2) * b + (u3 - u2) * m1;
}

/** True if layer `rel` keeps its values in `relative` (and its Free handles in free_rel). */
export const relLayer = (p: Phaser, rel: boolean) => rel && p.mode !== 'relative';

/** Free spline handles [out, in] of `attr` in one layer of a step, if Free. */
export function freeOf(p: Phaser, s: PhaserStep, attr: string, rel: boolean): [number, number] | undefined {
  return (relLayer(p, rel) ? s.free_rel : s.free)?.[attr];
}

/** Value of `attr` at cycle position `x` in the phaser's own layer, Size applied; undefined if no step sets it. */
export function value(p: Phaser, attr: string, x: number): number | undefined {
  return layerValue(p, attr, x, p.mode === 'relative');
}

/** Value of `attr` at `x` in the absolute (`rel` false) or relative layer (phaser.rs layer_value). */
export function layerValue(p: Phaser, attr: string, x: number, rel: boolean, unit?: FixtureId, ty?: string): number | undefined {
  const n = p.steps.length;
  let last: number | undefined;
  for (const s of p.steps) { last = layerOf(p, s, attr, rel, unit, ty); if (last !== undefined) break; }
  if (last === undefined) return undefined;
  // Gaps: absolute holds the step before; relative adds nothing (offset 0, phaser.rs).
  const vals = p.steps.map((s) => (last = layerOf(p, s, attr, rel, unit, ty) ?? (rel ? 0 : last!)));

  x = mod1(x);
  const [starts, durs] = timeline(p, attr);
  // After the last step (a rest before the measure ends): intensity off, others rest at step 1.
  const end = starts[n - 1] + durs[n - 1];
  // Steps that fill the cycle can add up a hair short of 1: no rest then (phaser.rs).
  if (end < 1 - 1e-4 && x >= end) return sized(p, attr, vals, isIntensity(attr) && !rel ? 0 : vals[0], rel);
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
    const accel = step.ease?.[attr]?.[0] ?? step.accel ?? -1;
    const decel = next.ease?.[attr]?.[1] ?? next.decel ?? -1;
    const own = (s: PhaserStep) => freeOf(p, s, attr, rel);
    const d = b - a, fo = own(step), fi = own(next);
    const m0 = fo ? d + 3 * fo[0] : (1 + clampEase(accel)) * d;
    const m1 = fi ? d - 3 * fi[1] : (1 + clampEase(decel)) * d;
    v = hermite(a, b, m0, m1, u);
  }
  return sized(p, attr, vals, v, rel);
}

function sized(p: Phaser, attr: string, vals: number[], v: number, rel: boolean): number {
  const size = Math.max(0, p.size ?? 1);
  if (size === 1) return v;
  if (isIntensity(attr) || rel) return v * size;
  const mid = (Math.min(...vals) + Math.max(...vals)) / 2;
  return mid + (v - mid) * size;
}

const clamp01 = (v: number) => Math.max(0, Math.min(1, v));

/** Slope factor of a quarter sine as a Hermite end slope (model.rs SINE_EASE). */
export const SINE_EASE = Math.PI / 2 - 1;

/**
 * MA3's Position phaser start: a relative Pan/Tilt circle of radius `r`
 * around where the fixtures point, 20 BPM, one beat a step, each axis
 * eased like a sine so it draws a real circle (model.rs Phaser::circle).
 */
export function circle(id: number, name: string, r = 0.1): Phaser {
  const pts: [number, number][] = [[0, r], [r, 0], [0, -r], [-r, 0]];
  const fast = (d: number) => (d === 0 ? SINE_EASE : -1);
  return {
    id, name, mode: 'relative', bpm: 20, phase_from: 0, phase_to: 360, width: 1, transition: 1, size: 1, wings: 0, blocks: 0, timing: 2,
    steps: pts.map(([p, t]) => ({
      values: { Pan: p, Tilt: t }, accel: -1, decel: -1,
      ease: { Pan: [fast(p), fast(p)], Tilt: [fast(t), fast(t)] },
    })),
  };
}

/** A two-step wave on one attribute, one cycle a beat (model.rs Phaser::wave). */
export function wave(id: number, name: string, attr: string, low: number, high: number): Phaser {
  return {
    id, name, mode: 'absolute', bpm: 60, phase_from: 0, phase_to: 360, width: 0.5, measure: 1, transition: 1, size: 1, wings: 0, blocks: 0, timing: 2,
    steps: [low, high].map((v) => ({ values: { [attr]: v }, accel: -1, decel: -1 })),
  };
}
