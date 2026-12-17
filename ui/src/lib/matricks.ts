// TS port of pult-core matricks.rs (MA3 MAtricks with X / Y / Z axes and
// Layers). Keep the two in step: the shuffle order test pins both.

import type { Align, Matricks, MatricksAxis, MatricksLayer } from './types';
import { NO_AXIS } from './types';

export type AxisId = 'x' | 'y' | 'z';
export const AXIS_IDS: AxisId[] = ['x', 'y', 'z'];
export const AXIS_COLOUR: Record<AxisId, string> = { x: '#b8454a', y: '#3f6fb8', z: '#3f8f5a' };
export const LAYERS: { id: MatricksLayer; name: string; unit: string; max: number }[] = [
  { id: 'fade', name: 'Fade', unit: 's', max: 600 },
  { id: 'delay', name: 'Delay', unit: 's', max: 600 },
  { id: 'speed', name: 'Speed', unit: 'BPM', max: 600 },
  { id: 'phase', name: 'Phase', unit: '°', max: 3600 },
];

export type Cell = [number, number, number];
/** Where MAtricks put a fixture on one axis. */
export interface Place { unit: number; units: number; slot: [number, number]; t: number; group: number; wing: number }

const gridOff = (a: MatricksAxis) => a.block <= 1 && a.group <= 1 && a.wings <= 1 && a.width <= 1 && !a.shuffle && !a.shift && a.step == null;
const hasLayersOf = (a: MatricksAxis) => !!(a.fade || a.delay || a.speed || a.phase);
const axes = (m: Matricks) => [m.x, m.y, m.z];
/** The axis as it acts (Active off = plain). */
const eff = (m: Matricks, a: MatricksAxis) => (m.active ? a : NO_AXIS);

/** Plain: nothing splits or spreads the selection (Active off counts). */
export const isOff = (m: Matricks) => !m.active || axes(m).every((a) => gridOff(a) && !hasLayersOf(a));
export const hasLayers = (m: Matricks) => m.active && axes(m).some(hasLayersOf);
export const axisUsed = (a: MatricksAxis) => !gridOff(a) || a.invert || hasLayersOf(a);
/** Any setting at all, also with Active off (the window's Reset / pool). */
export const anyUsed = (m: Matricks) => axes(m).some(axisUsed) || m.align !== 'off';
/** Neutral: an "off" pool object (Wings 1, Shuffle 0, Phase 0→0, Fade 0→0, …): set, but it splits and spreads nothing. */
export const isNeutral = (m: Matricks) => axes(m).every((a) => gridOff(a) && LAYERS.every(({ id }) => !a[id] || (a[id] as number[]).every((v) => !v)));

/** Fisher-Yates with the engine's xorshift (u64): same seed, same order. */
export function shuffled(seed: number, n: number): number[] {
  const out = Array.from({ length: n }, (_, i) => i);
  if (!seed) return out;
  const M = (1n << 64n) - 1n;
  let s = BigInt(seed) & M;
  for (let i = n - 1; i >= 1; i--) {
    s ^= (s << 13n) & M;
    s ^= s >> 7n;
    s ^= (s << 17n) & M;
    const j = Number(s % BigInt(i + 1));
    [out[i], out[j]] = [out[j], out[i]];
  }
  return out;
}

/** Fan slot of unit u among `units` after Groups and Wings: [i, count, group, wing]. */
function slot(a: MatricksAxis, u: number, units: number): [number, number, number, number] {
  let i = u, cnt = units, group = 0, wing = 0;
  if (a.group > 1) { group = Math.floor(i / a.group); i %= a.group; cnt = Math.min(cnt, a.group); }
  if (a.wings > 1 && cnt > 0) {
    const part = Math.ceil(cnt / a.wings);
    wing = Math.floor(i / part);
    const start = wing * part, end = Math.min(start + part, cnt) - 1;
    i = wing % 2 === 1 ? end - i : i - start;
    cnt = part;
  }
  return [i, cnt, group, wing];
}

const mod = (a: number, n: number) => ((a % n) + n) % n;

/** Cells after Width (an axis folds into the next one). */
export function fold(m: Matricks, cells: Cell[]): Cell[] {
  let out = cells.map((c) => [...c] as Cell);
  if (!m.active) return out;
  const span = (k: number) => { const v = out.map((c) => c[k]); return v.length ? Math.max(...v) - Math.min(...v) + 1 : 1; };
  for (const [k, a] of [[0, m.x], [1, m.y]] as const) {
    if (a.width <= 1) continue;
    const w = a.width, next = span(k + 1);
    out = out.map((c) => { const n = [...c] as Cell; n[k] = mod(c[k], w); n[k + 1] = c[k + 1] + Math.floor(c[k] / w) * next; return n; });
  }
  return out;
}

/** Where MAtricks put every fixture, per axis [X, Y, Z]. */
export function places(m: Matricks, cells: Cell[]): [Place, Place, Place][] {
  const f = fold(m, cells);
  const per = [0, 1, 2].map((k) => {
    const a = eff(m, axes(m)[k]);
    const lines = [...new Set(f.map((c) => c[k]))].sort((p, q) => p - q);
    const n = lines.length;
    const posOf: number[] = [];
    shuffled(a.shuffle, n).forEach((r, pos) => (posOf[r] = pos));
    const b = Math.max(1, a.block);
    const units = Math.ceil(n / b);
    return f.map((c): Place => {
      let pos = posOf[lines.indexOf(c[k])];
      if (a.shift && n > 0) pos = mod(pos + a.shift, n);
      const unit = Math.floor(pos / b);
      const [i, cnt, group, wing] = slot(a, unit, units);
      return { unit, units, slot: [i, cnt], t: cnt <= 1 ? 0 : i / (cnt - 1), group, wing };
    });
  });
  return f.map((_, i) => [per[0][i], per[1][i], per[2][i]]);
}

/** In the Y and Z steps (X: the programmer's step)? */
export const inYZStep = (m: Matricks, p: Place[]) => !m.active || ([[m.y, p[1]], [m.z, p[2]]] as const).every(([a, pl]) => a.step == null || pl.unit === a.step);

/** Fan position for a layer. A whole-circle Phase range (0 > 360) wraps, so the fixtures share
 *  the circle out evenly (3 fixtures: 0, 120, 240) instead of the last landing on the first (MA3). */
function layerT(l: MatricksLayer, from: number, to: number, p: Place): number {
  const [i, cnt] = p.slot;
  const span = Math.abs(to - from);
  return l === 'phase' && cnt > 1 && span >= 360 && Math.abs(span % 360) < 1e-3 ? i / cnt : p.t;
}

/** A layer's value: each axis that sets it adds From + (To - From) * position. Null when none does. */
export function layer(m: Matricks, p: Place[], l: MatricksLayer): number | null {
  if (!m.active) return null;
  let v: number | null = null;
  axes(m).forEach((a, k) => { const r = a[l]; if (r) v = (v ?? 0) + r[0] + (r[1] - r[0]) * layerT(l, r[0], r[1], p[k]); });
  return v;
}

// ---- along X (fans, Align, Next / Prev) ----

/** X unit (Next / Prev step) of each fixture. */
export const units = (m: Matricks, cells: Cell[]) => places(m, cells).map((p) => p[0].unit);
export const stepsOf = (us: number[]) => (us.length ? Math.max(...us) + 1 : 0);

/** Fixtures in the X step (all for null) that are also in the Y / Z steps, sorted by X unit. */
export function activeOf(m: Matricks, ps: Place[][], step: number | null): number[] {
  return ps.map((_, i) => i).filter((i) => (step === null || ps[i][0].unit === step) && inYZStep(m, ps[i])).sort((a, b) => ps[a][0].unit - ps[b][0].unit);
}

/** Fan slot [i, n] of each of these X units: counted among themselves, then X Groups / Wings. */
export function slotsOf(m: Matricks, us: number[]): [number, number][] {
  const distinct = [...new Set(us)].sort((a, b) => a - b);
  const a = eff(m, m.x);
  return us.map((u) => { const [i, n] = slot(a, distinct.indexOf(u), distinct.length); return [i, n]; });
}
export const positionsOf = (m: Matricks, us: number[]) => slotsOf(m, us).map(([i, n]) => (n <= 1 ? 0 : i / (n - 1)));

export const row = (n: number): Cell[] => Array.from({ length: n }, (_, k) => [k, 0, 0]);
export const stepCount = (m: Matricks, n: number) => stepsOf(units(m, row(n)));
export const active = (m: Matricks, n: number, step: number | null) => activeOf(m, places(m, row(n)), step);
/** Fan positions of n fixtures in a row, in that order (no Shuffle). */
export function positions(m: Matricks, n: number): number[] {
  const b = m.active ? Math.max(1, m.x.block) : 1;
  return positionsOf(m, Array.from({ length: n }, (_, k) => Math.floor(k / b)));
}

export function weight(a: Align, t: number): number {
  switch (a) {
    case 'off': return 1;
    case 'fan': return 2 * t - 1;
    case 'rise': return t;
    case 'fall': return 1 - t;
    case 'edges': return Math.abs(2 * t - 1);
    case 'centre': return 1 - Math.abs(2 * t - 1);
  }
}

export const ALIGNS: { id: Align; sym: string; name: string }[] = [
  { id: 'off', sym: 'Off', name: 'no fan' }, { id: 'fan', sym: '/', name: 'fan out' }, { id: 'rise', sym: '<', name: 'ramp up' }, { id: 'fall', sym: '>', name: 'ramp down' },
  { id: 'edges', sym: '><', name: 'edges most' }, { id: 'centre', sym: '<>', name: 'centre most' },
];

/** True when MAtricks change the grid's shape (MA3 MAtricks Transformation). */
export const transforms = (m: Matricks) => m.active && axes(m).some((a) => a.block > 1 || a.group > 1 || a.wings > 1 || a.width > 1 || !!a.shuffle || !!a.shift);

/**
 * Where each fixture sits after MAtricks (MA3 "MAtricks Transformation"):
 * x = its X fan slot (fixtures in one block or grid column share it),
 * y = its X group / wing (each its own row, a mirrored wing reads right to
 * left under the first), plus its Y line when Y is in play.
 */
export function transformCells(m: Matricks, ps: Place[][]): { x: number; y: number }[] {
  const yLines = m.active && (m.x.width > 1 || axisUsed(m.y));
  const ys = Math.max(1, ...ps.map((p) => p[1].units));
  return ps.map(([px, py]) => {
    const rowX = px.group * Math.max(1, m.x.wings) + px.wing;
    return { x: px.slot[0], y: yLines ? rowX * ys + py.unit : rowX };
  });
}

/** Short text of a layer value: "2s", "90°", "120bpm". */
export function layerText(l: MatricksLayer, v: number): string {
  return l === 'phase' ? `${Math.round(v)}°` : l === 'speed' ? `${Math.round(v)}bpm` : `${+v.toFixed(1)}s`;
}

/** Colours for MAtricks rows (wings / groups), shared by the Layout view and Selection grid. */
export const ROW_COLOURS = ['#4fb0a8', '#a58be0', '#d89a2a', '#6f9be8', '#d97a9a', '#9bc46a'];
