// MA3 MAtricks with X / Y / Z axes and Layers (prototype model, thread
// "Bring MAtricks up to MA3"). Per axis: Block, Group, Wings, Width,
// Shuffle, Shift and the Next/Prev step; Layers spread Fade, Delay, Speed
// and Phase From -> To along each axis.

export type AxisId = 'x' | 'y' | 'z';
export const AXIS_IDS: AxisId[] = ['x', 'y', 'z'];
export const AXIS_COLOUR: Record<AxisId, string> = { x: '#b8454a', y: '#3f6fb8', z: '#3f8f5a' };

export interface MxAxis { block: number; group: number; wings: number; width: number; shuffle: number; shift: number; invert: boolean; step: number | null }
export type Range = [number, number] | null;
export type LayerId = 'fade' | 'delay' | 'speed' | 'phase';
export const LAYERS: { id: LayerId; name: string; unit: string; max: number }[] = [
  { id: 'fade', name: 'Fade', unit: 's', max: 600 },
  { id: 'delay', name: 'Delay', unit: 's', max: 600 },
  { id: 'speed', name: 'Speed', unit: 'BPM', max: 600 },
  { id: 'phase', name: 'Phase', unit: '°', max: 3600 },
];
export type Layers = Record<LayerId, Range>;
export interface Mx {
  active: boolean;
  axes: Record<AxisId, MxAxis>;
  layers: Record<AxisId, Layers>;
  shuffleMode: 'auto' | 'linked' | 'unlinked';
  invertStyle: 'pan' | 'tilt' | 'pantilt' | 'all';
  transform: 'none' | 'mirror';
}

export const NO_AXIS: MxAxis = { block: 0, group: 0, wings: 0, width: 0, shuffle: 0, shift: 0, invert: false, step: null };
const NO_LAYERS: Layers = { fade: null, delay: null, speed: null, phase: null };
export const NO_MX: Mx = {
  active: true,
  axes: { x: { ...NO_AXIS }, y: { ...NO_AXIS }, z: { ...NO_AXIS } },
  layers: { x: { ...NO_LAYERS }, y: { ...NO_LAYERS }, z: { ...NO_LAYERS } },
  shuffleMode: 'auto', invertStyle: 'pan', transform: 'none',
};

export const axisUsed = (a: MxAxis) => a.block > 1 || a.group > 1 || a.wings > 1 || a.width > 1 || a.shuffle > 0 || a.shift !== 0 || a.invert || a.step !== null;
export const layersUsed = (l: Layers) => Object.values(l).some((r) => r !== null);
export const mxUsed = (m: Mx) => AXIS_IDS.some((a) => axisUsed(m.axes[a]) || layersUsed(m.layers[a]));

/** Width folds an axis into the next one: XWidth 3 makes columns of three, each extra row going to Y (Y into Z). */
export function fold(m: Mx, cells: [number, number, number][]): [number, number, number][] {
  let out = cells.map((c) => [...c] as [number, number, number]);
  const span = (k: number) => { const v = out.map((c) => c[k]); return v.length ? Math.max(...v) - Math.min(...v) + 1 : 1; };
  for (const [k, id] of [[0, 'x'], [1, 'y']] as const) {
    const w = m.axes[id].width;
    if (w <= 1) continue;
    const next = span(k + 1);
    out = out.map((c) => { const n = [...c] as [number, number, number]; n[k] = c[k] % w; n[k + 1] = c[k + 1] + Math.floor(c[k] / w) * next; return n; });
  }
  return out;
}

function shuffled(seed: number, n: number): number[] {
  const out = Array.from({ length: n }, (_, i) => i);
  if (!seed) return out;
  const M = (1n << 64n) - 1n;
  let s = BigInt(seed) & M;
  for (let i = n - 1; i >= 1; i--) {
    s ^= (s << 13n) & M; s ^= s >> 7n; s ^= (s << 17n) & M;
    const j = Number(s % BigInt(i + 1));
    [out[i], out[j]] = [out[j], out[i]];
  }
  return out;
}

export interface AxisPlace { unit: number; units: number; t: number; wing: number; group: number }

/** Per fixture and axis: its unit (Next step), and fan position 0..1 after Groups and Wings. */
export function place(m: Mx, cells: [number, number, number][]): Record<AxisId, AxisPlace>[] {
  const f = fold(m, cells);
  const per = AXIS_IDS.map((id, k) => {
    const a = m.axes[id];
    const lines = [...new Set(f.map((c) => c[k]))].sort((p, q) => p - q);
    const ord = shuffled(a.shuffle, lines.length);
    const posOf: number[] = [];
    ord.forEach((r, pos) => (posOf[r] = pos));
    const n = lines.length, b = Math.max(1, a.block);
    const units = Math.ceil(n / b);
    return f.map((c): AxisPlace => {
      let pos = posOf[lines.indexOf(c[k])];
      if (a.shift) pos = (((pos + a.shift) % n) + n) % n;
      const unit = Math.floor(pos / b);
      let i = unit, cnt = units, group = 0, wing = 0;
      if (a.group > 1) { group = Math.floor(i / a.group); i %= a.group; cnt = Math.min(cnt, a.group); }
      if (a.wings > 1 && cnt > 0) {
        const part = Math.ceil(cnt / a.wings);
        wing = Math.floor(i / part);
        const start = wing * part, end = Math.min(start + part, cnt) - 1;
        i = wing % 2 === 1 ? end - i : i - start;
        cnt = part;
      }
      return { unit, units, t: cnt <= 1 ? 0 : i / (cnt - 1), wing, group };
    });
  });
  return f.map((_, i) => ({ x: per[0][i], y: per[1][i], z: per[2][i] }));
}

/** Is the fixture in the current X / Y / Z step (all axes with a step must match)? */
export const inStep = (m: Mx, p: Record<AxisId, AxisPlace>) => AXIS_IDS.every((a) => m.axes[a].step === null || p[a].unit === m.axes[a].step);

/** A layer's value for a fixture: each axis with that layer adds From + (To - From) * t. Null when no axis sets it. */
export function layerValue(m: Mx, p: Record<AxisId, AxisPlace>, l: LayerId): number | null {
  let v: number | null = null;
  for (const a of AXIS_IDS) {
    const r = m.layers[a][l];
    if (r) v = (v ?? 0) + r[0] + (r[1] - r[0]) * p[a].t;
  }
  return v;
}

/** Interleave from older shows becomes X Width (same Next/Prev steps). */
export const fromOld = (old: { blocks: number; groups: number; wings: number; interleave: number; shuffle: number; axis: string }): Mx => {
  const m: Mx = structuredClone(NO_MX);
  const id: AxisId = old.axis === 'y' ? 'y' : 'x';
  Object.assign(m.axes[id], { block: old.blocks, group: old.groups, wings: old.wings, shuffle: old.shuffle });
  m.axes.x.width = old.interleave;
  return m;
};
