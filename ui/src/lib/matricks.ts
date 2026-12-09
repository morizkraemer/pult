// TS port of pult-core matricks.rs, for previews. Keep the two in step.

import type { Align, Matricks } from './types';

const block = (m: Matricks) => Math.max(1, m.blocks);

/** Selection indexes in MAtricks order (Shuffle). Same xorshift as the engine (u64). */
export function order(m: Matricks, n: number): number[] {
  const out = Array.from({ length: n }, (_, i) => i);
  if (!m.shuffle) return out;
  const M = (1n << 64n) - 1n;
  let s = BigInt(m.shuffle) & M;
  for (let i = n - 1; i >= 1; i--) {
    s ^= (s << 13n) & M;
    s ^= s >> 7n;
    s ^= (s << 17n) & M;
    const j = Number(s % BigInt(i + 1));
    [out[i], out[j]] = [out[j], out[i]];
  }
  return out;
}

/** Unit of each fixture from its selection-grid cell (same as Matricks::units). */
export function units(m: Matricks, cells: [number, number][]): number[] {
  const coord = ([x, y]: [number, number]) => (m.axis === 'y' ? y : m.axis === 'xy' ? x + y : x);
  const lines = [...new Set(cells.map(coord))].sort((a, b) => a - b);
  const ord = order(m, lines.length);
  const posOf: number[] = [];
  ord.forEach((r, pos) => (posOf[r] = pos));
  return cells.map((c) => Math.floor(posOf[lines.indexOf(coord(c))] / block(m)));
}

export function stepsOf(m: Matricks, us: number[]): number {
  const n = us.length ? Math.max(...us) + 1 : 0;
  return m.interleave > 1 ? Math.min(n, m.interleave) : n;
}

export const stepOfUnit = (m: Matricks, u: number) => (m.interleave > 1 ? u % m.interleave : u);

/** Active indexes sorted by unit (stable). */
export function activeOf(m: Matricks, us: number[], step: number | null): number[] {
  return us.map((_, i) => i).filter((i) => step === null || stepOfUnit(m, us[i]) === step).sort((a, b) => us[a] - us[b]);
}

/** Fan position 0..1 per unit of the active fixtures (Groups, Wings). */
export function positionsOf(m: Matricks, us: number[]): number[] {
  const distinct = [...new Set(us)].sort((a, b) => a - b);
  return us.map((u) => {
    let i = distinct.indexOf(u);
    let cnt = distinct.length;
    if (m.groups > 1) { i %= m.groups; cnt = Math.min(cnt, m.groups); }
    if (m.wings > 1 && cnt > 0) {
      const part = Math.ceil(cnt / m.wings);
      const wing = Math.floor(i / part), start = wing * part, end = Math.min(start + part, cnt) - 1;
      i = wing % 2 === 1 ? end - i : i - start;
      cnt = part;
    }
    return cnt <= 1 ? 0 : i / (cnt - 1);
  });
}

const row = (n: number): [number, number][] => Array.from({ length: n }, (_, k) => [k, 0]);
export const stepCount = (m: Matricks, n: number) => stepsOf(m, units(m, row(n)));
/** Fan positions of n fixtures in a row, in order. */
export const positions = (m: Matricks, n: number) => positionsOf(m, Array.from({ length: n }, (_, k) => Math.floor(k / block(m))));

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

export const AXES: { id: 'x' | 'y' | 'xy'; name: string }[] = [
  { id: 'x', name: 'X: columns' }, { id: 'y', name: 'Y: rows' }, { id: 'xy', name: 'X+Y: diagonals' },
];

/** True when MAtricks change the grid's shape (MA3 MAtricks Transformation). */
export const transforms = (m: Matricks) => m.blocks > 1 || m.groups > 1 || m.wings > 1 || m.shuffle > 0;

/**
 * Where each fixture sits after MAtricks (MA3 "MAtricks Transformation"):
 * x = its fan position (fixtures in one block or grid line share it),
 * y = its group / wing (Groups and Wings each get their own rows, a mirrored
 * wing reads right to left under the first). `us` from `units`.
 */
export function transformCells(m: Matricks, us: number[]): { x: number; y: number }[] {
  const distinct = [...new Set(us)].sort((a, b) => a - b);
  return us.map((u) => {
    let i = distinct.indexOf(u), cnt = distinct.length, y = 0;
    if (m.groups > 1) { y = Math.floor(i / m.groups); i %= m.groups; cnt = Math.min(cnt, m.groups); }
    if (m.wings > 1 && cnt > 0) {
      const part = Math.ceil(cnt / m.wings);
      const wing = Math.floor(i / part), start = wing * part, end = Math.min(start + part, cnt) - 1;
      i = wing % 2 === 1 ? end - i : i - start;
      y = y * m.wings + wing;
    }
    return { x: i, y };
  });
}

/** Colours for MAtricks rows (wings / groups), shared by the Layout view and Selection grid. */
export const ROW_COLOURS = ['#4fb0a8', '#a58be0', '#d89a2a', '#6f9be8', '#d97a9a', '#9bc46a'];
