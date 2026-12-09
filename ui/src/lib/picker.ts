// Color picker (canvas "Pult: Color picker", boards A-F): colour maths, the
// Pult gel book and gel import. Pure functions, tested in picker.test.ts.

import { hexRgb, rgbOf, type Rgb } from './color';
import { channelOf } from './channels';
import { modeOf, parts, unitAttributes } from './fixtureId';
import type { ChannelDef, FixtureId, Show } from './types';

/** Hue in degrees, saturation and brightness 0..1. */
export type Hsb = [number, number, number];

export function hsbRgb([h, s, b]: Hsb): Rgb {
  const hh = (((h % 360) + 360) % 360) / 60;
  const c = b * s;
  const x = c * (1 - Math.abs((hh % 2) - 1));
  const [r, g, bl] = hh < 1 ? [c, x, 0] : hh < 2 ? [x, c, 0] : hh < 3 ? [0, c, x] : hh < 4 ? [0, x, c] : hh < 5 ? [x, 0, c] : [c, 0, x];
  const m = b - c;
  return [r + m, g + m, bl + m];
}

export function rgbHsb([r, g, b]: Rgb): Hsb {
  const mx = Math.max(r, g, b), mn = Math.min(r, g, b), d = mx - mn;
  let h = 0;
  if (d > 1e-6) h = mx === r ? ((g - b) / d) % 6 : mx === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [((h * 60) + 360) % 360, mx > 1e-6 ? d / mx : 0, mx];
}

export const rgbCss = (c: Rgb) => `rgb(${c.map((v) => Math.round(Math.max(0, Math.min(1, v)) * 255)).join(',')})`;
export const hexOf = (c: Rgb) => '#' + c.map((v) => Math.round(Math.max(0, Math.min(1, v)) * 255).toString(16).padStart(2, '0')).join('');

/** sRGB colour of a black body at `k` Kelvin (Planckian locus, Kim et al.
 * spline to CIE xy, then sRGB, brightest channel 1). */
export function kelvinRgb(k: number): Rgb {
  const T = Math.max(1667, Math.min(25000, k));
  const x = T <= 4000
    ? -0.2661239e9 / T ** 3 - 0.2343589e6 / T ** 2 + 0.8776956e3 / T + 0.17991
    : -3.0258469e9 / T ** 3 + 2.1070379e6 / T ** 2 + 0.2226347e3 / T + 0.24039;
  const y = T <= 2222 ? -1.1063814 * x ** 3 - 1.3481102 * x ** 2 + 2.18555832 * x - 0.20219683
    : T <= 4000 ? -0.9549476 * x ** 3 - 1.37418593 * x ** 2 + 2.09137015 * x - 0.16748867
    : 3.081758 * x ** 3 - 5.8733867 * x ** 2 + 3.75112997 * x - 0.37001483;
  const X = x / y, Y = 1, Z = (1 - x - y) / y;
  const lin = [3.2406 * X - 1.5372 * Y - 0.4986 * Z, -0.9689 * X + 1.8758 * Y + 0.0415 * Z, 0.0557 * X - 0.204 * Y + 1.057 * Z].map((v) => Math.max(0, v));
  const m = Math.max(...lin);
  const gamma = (v: number) => (v <= 0.0031308 ? 12.92 * v : 1.055 * v ** (1 / 2.4) - 0.055);
  return lin.map((v) => gamma(v / m)) as Rgb;
}

export interface Gel { key: string; name: string; rgb: Rgb; section?: string }

const KELVIN: [number, string][] = [[1800, 'Candle'], [2200, 'Sodium'], [2700, 'Household'], [3200, 'Tungsten'], [4300, 'Cool white'],
  [5600, 'Daylight'], [6500, 'Overcast'], [8000, 'Shade'], [10000, 'Blue sky']];
// Pult's own stage colours: names as LDs say them, values first guesses to
// tune on real fixtures (not any maker's gel data).
const STAGE: [string, string][] = [['Deep Red', '#c00010'], ['Primary Red', '#ff0010'], ['Scarlet', '#ff2040'], ['Fire', '#ff3800'],
  ['Orange', '#ff7000'], ['Amber', '#ffa020'], ['Gold', '#ffc030'], ['Straw', '#ffe090'], ['Yellow', '#ffee00'], ['Lime', '#b0ff20'],
  ['Green', '#00c040'], ['Moss', '#40a060'], ['Teal', '#00a8a0'], ['Cyan', '#00e0ff'], ['Light Blue', '#90c8ff'], ['Steel Blue', '#a8d8ff'],
  ['Sky Blue', '#3090ff'], ['Primary Blue', '#0040ff'], ['Deep Blue', '#1010c0'], ['Congo Blue', '#2a0090'], ['Lavender', '#a088ff'],
  ['Purple', '#8020d0'], ['Magenta', '#ff00c0'], ['Surprise Pink', '#d890ff'], ['Rose Pink', '#ff50a0'], ['Light Pink', '#ffb0cc'],
  ['Salmon', '#ff8070'], ['White', '#ffffff']];

export const PULT_BOOK: Gel[] = [
  ...KELVIN.map(([k, name]) => ({ key: `${k} K`, name, rgb: kelvinRgb(k), section: 'White' })),
  ...STAGE.map(([name, hex], i) => ({ key: `P${String(i + 1).padStart(2, '0')}`, name, rgb: hexRgb(hex)!, section: 'Stage colours' })),
];

/** Gels from a file: JSON `[{key?, name, color: "#rrggbb"}]` (or `rgb: [r,g,b]`
 * 0..1 or 0..255), or CSV / TSV lines `key, name, #rrggbb`. Bad lines are
 * skipped. */
export function parseGels(text: string): Gel[] {
  const t = text.trim();
  const out: Gel[] = [];
  const toRgb = (c: unknown): Rgb | undefined => {
    if (typeof c === 'string') return hexRgb(c.startsWith('#') ? c : `#${c}`);
    if (Array.isArray(c) && c.length >= 3 && c.every((v) => typeof v === 'number')) {
      const big = c.some((v) => v > 1);
      return c.slice(0, 3).map((v) => Math.max(0, Math.min(1, big ? v / 255 : v))) as Rgb;
    }
    return undefined;
  };
  if (t.startsWith('[') || t.startsWith('{')) {
    let data: unknown;
    try { data = JSON.parse(t); } catch { return []; }
    const list = Array.isArray(data) ? data : (data as { gels?: unknown[] }).gels ?? [];
    for (const g of list as Record<string, unknown>[]) {
      const rgb = toRgb(g?.color ?? g?.hex ?? g?.rgb);
      const name = String(g?.name ?? '').trim();
      if (rgb && name) out.push({ key: String(g.key ?? g.number ?? '').trim(), name, rgb });
    }
    return out;
  }
  for (const line of t.split(/\r?\n/)) {
    const cells = line.split(/[,;\t]/).map((c) => c.trim().replace(/^"|"$/g, ''));
    const hi = cells.findIndex((c) => /^#?[0-9a-f]{6}$/i.test(c));
    if (hi < 0) continue;
    const rest = cells.filter((_, i) => i !== hi && cells[i] !== '');
    const rgb = toRgb(cells[hi]);
    if (!rgb || !rest.length) continue;
    out.push(rest.length >= 2 ? { key: rest[0], name: rest[1], rgb } : { key: '', name: rest[0], rgb });
  }
  return out;
}

/** The colour a unit shows from values (wheels: slot colour, both wheels multiplied). */
export function unitRgb(show: Show, id: FixtureId, vals: Record<string, number> | undefined): Rgb | undefined {
  if (!vals) return undefined;
  const base = rgbOf(vals, { show, id });
  const ch2 = channelOf(show, id, 'Color2');
  const v2 = vals.Color2;
  if (ch2 && v2 !== undefined) {
    const r = ch2.ranges?.find((x) => x.from <= v2 + 0.002 && v2 <= x.to + 0.002);
    const c2 = hexRgb(r?.color);
    if (c2) return (base ?? [1, 1, 1]).map((v, i) => v * c2[i]) as Rgb;
  }
  return base;
}

/** A colour wheel of a unit: the first (`ColorWheel`) or `Color2`, `Color3` …. */
export const isWheelAttr = (a: string) => a === 'ColorWheel' || /^Color\d+$/.test(a);

export interface WheelInfo {
  attr: string; label: string; type: string; typeName: string; units: FixtureId[];
  slots: { name: string; value: number; rgb: Rgb; index: number }[];
  other: { name: string; value: number }[];
}

/** Colour wheels of the selected units, one entry per fixture type and wheel. */
export function wheelsOf(show: Show, units: FixtureId[]): WheelInfo[] {
  const out: WheelInfo[] = [];
  for (const u of units) {
    const f = show.fixtures.find((x) => x.id === parts(u).fixture);
    if (!f) continue;
    for (const a of unitAttributes(show, u).filter(isWheelAttr)) {
      let w = out.find((x) => x.type === f.fixture_type && x.attr === a);
      if (!w) {
        const ch: ChannelDef | undefined = channelOf(show, u, a);
        if (!ch?.ranges?.length) continue;
        const ft = show.fixture_types.find((t) => t.id === f.fixture_type);
        const n = a === 'ColorWheel' ? 1 : parseInt(a.slice(5));
        const slots = ch.ranges.flatMap((r) => { const c = hexRgb(r.color); return c ? [{ name: r.name, value: (r.from + r.to) / 2, rgb: c }] : []; })
          .map((s, i) => ({ ...s, index: i + 1 }));
        if (!slots.length) continue;
        const other = ch.ranges.filter((r) => !hexRgb(r.color)).map((r) => ({ name: r.name, value: (r.from + r.to) / 2 }));
        w = { attr: a, label: `Color wheel ${n}`, type: f.fixture_type, typeName: ft?.name ?? f.fixture_type, units: [], slots, other };
        out.push(w);
      }
      w.units.push(u);
    }
  }
  return out;
}

/** Pairs of slots of two wheels nearest `target` (the colours multiply). */
export function wheelPairs(a: WheelInfo, b: WheelInfo, target: Rgb, n = 6) {
  const white = (c: Rgb) => c.every((v) => v >= 0.99);
  const d = (c: Rgb) => c.reduce((s, v, i) => s + (v - target[i]) ** 2, 0);
  const all = a.slots.flatMap((x) => b.slots.map((y) => ({ a: x, b: y, rgb: x.rgb.map((v, i) => v * y.rgb[i]) as Rgb })))
    .filter((p) => !(white(p.a.rgb) && white(p.b.rgb)));
  return all.sort((p, q) => d(p.rgb) - d(q.rgb)).slice(0, n);
}

/** Selected units that carry colour (their own or their cells'). */
export function colorUnits(show: Show, ids: FixtureId[]): FixtureId[] {
  const isColor = (a: string) => ['ColorR', 'ColorG', 'ColorB'].includes(a) || isWheelAttr(a) || a.startsWith('ColorSub_');
  const out: FixtureId[] = [];
  for (const id of ids) {
    if (unitAttributes(show, id).some(isColor)) { out.push(id); continue; }
    const m = modeOf(show, parts(id).fixture);
    const cells = new Set((m?.channels ?? []).map((c) => c.cell ?? 0).filter((c) => c > 0));
    for (const c of cells) {
      const cid = `${parts(id).fixture}.${c}`;
      if (unitAttributes(show, cid).some(isColor)) out.push(cid);
    }
  }
  return out;
}

/** Picker window size (boards A, D): L has Q, readout, step chip; M field + B + info; S field + thin B. */
export function pickerSize(w: number, h: number): 'L' | 'M' | 'S' {
  if (w >= 560 && h >= 330) return 'L';
  if (w >= 330 && h >= 190) return 'M';
  return 'S';
}
