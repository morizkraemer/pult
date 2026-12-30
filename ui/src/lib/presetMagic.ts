// Range presets (MA3 calls it MAgic): a preset made of a few points; the fixtures between
// them get the values in between, whatever number of fixtures there is.
// Mock-up, branch only: the points live in the show's UI map and the engine
// does not play them yet. A point is another preset (linked) or own values.
import { engine } from './engine.svelte';
import { places, row } from './matricks';
import { fixedLevels } from './presetSteps';
import { presetPicture, type Picture } from './presetPicture';
import { rgbOf } from './color';
import { groupOf } from './attributes';
import type { AttributeValues, Matricks, Preset, PresetKind, Show } from './types';

export type Src = { preset: number } | { values: AttributeValues };
/** All pool: a point picks its preset per feature group; a group it leaves out runs through. */
export type Parts = Partial<Record<PresetKind, Src>>;
export type Point = Src | { parts: Parts };
export interface Magic { on: boolean; points: Point[] }

const map = (show: Show | null | undefined) => ((show?.ui as Record<string, unknown> | undefined)?.presetMagic ?? {}) as Record<string, Magic>;
/** The preset's points, also while MAgic is off (they are kept). */
export const magicOf = (show: Show | null | undefined, p: Preset): Magic | undefined => map(show)[p.id];
export const isMagic = (show: Show | null | undefined, p: Preset) => !!magicOf(show, p)?.on;
export const setMagic = (p: Preset, m: Magic) => engine.fire({ cmd: 'set_ui', key: 'presetMagic', value: { ...map(engine.show), [p.id]: m } } as never);

/** One set of values for a preset: its shared ones, else its first type's or fixture's. */
export function oneSet(p: Preset): AttributeValues {
  const f = fixedLevels(p);
  return Object.assign({}, Object.values(f.fixtures)[0], Object.values(f.types)[0], f.shared);
}
export const pointValues = (show: Show, q: Point): AttributeValues => {
  if ('parts' in q) return Object.assign({}, ...Object.values(q.parts).map((s) => pointValues(show, s)));
  if ('values' in q) return q.values;
  const p = show.presets.find((x) => x.id === q.preset);
  return p ? oneSet(p) : {};
};

/** A point split by feature group (own values and All presets become own values). */
export function partsOf(show: Show, q: Point): Parts {
  if ('parts' in q) return q.parts;
  const out: Record<string, { values: AttributeValues }> = {};
  for (const [a, v] of Object.entries(pointValues(show, q))) (out[groupOf(a).kind] ??= { values: {} }).values[a] = v;
  return out as Parts;
}

/** Values at place `t` (0 = first point, 1 = last). An attribute some points
 *  leave out runs between the points that have it. */
export function valuesAt(points: AttributeValues[], t: number): AttributeValues {
  const out: AttributeValues = {}, n = points.length - 1;
  for (const a of new Set(points.flatMap((p) => Object.keys(p)))) {
    const has = points.flatMap((p, i) => (p[a] === undefined ? [] : [[n ? i / n : 0, p[a]] as const]));
    const hi = has.find((h) => h[0] >= t) ?? has[has.length - 1], lo = [...has].reverse().find((h) => h[0] <= t) ?? has[0];
    out[a] = hi[0] === lo[0] ? lo[1] : lo[1] + ((hi[1] - lo[1]) * (t - lo[0])) / (hi[0] - lo[0]);
  }
  return out;
}
/** What each of `n` fixtures in a row gets, with the preset's own MAtricks. */
export const spreadOver = (points: AttributeValues[], m: Matricks, n: number): AttributeValues[] => places(m, row(n)).map(([x]) => valuesAt(points, x.t));

export const css = (v: AttributeValues): string | undefined => { const c = rgbOf(v); return c && `rgb(${c.map((x) => Math.round(x * 255)).join(',')})`; };

/** The tile picture: the run of colours, or beams fanned out. */
export function magicPicture(show: Show, p: Preset): Picture | undefined {
  const m = magicOf(show, p);
  if (!m?.on || !m.points.length) return presetPicture(show, p);
  const vals = m.points.map((q) => pointValues(show, q));
  const steps = Array.from({ length: 24 }, (_, i) => valuesAt(vals, i / 23));
  const bands = steps.map(css);
  if (bands.every(Boolean)) return { kind: 'color', bands: bands as string[] };
  const a = mainAttr(vals);
  if (!a) return undefined;
  if (a === 'Pan' || a === 'Tilt') return { kind: 'curve', d: [0, 0.25, 0.5, 0.75, 1].map((t) => { const [x, y] = beam(valuesAt(vals, t)[a], 72); return `M50 14L${50 + x} ${14 + y}`; }).join('') };
  return { kind: 'dimmer', level: 1, fill: `M0 100 ${steps.map((s, i) => `L${(i * 100) / 23} ${100 - s[a] * 100}`).join('')} L100 100 Z` };
}
/** The attribute that changes most from point to point (what the preview draws). */
export function mainAttr(points: AttributeValues[]): string | undefined {
  const all = [...new Set(points.flatMap((p) => Object.keys(p)))];
  const span = (a: string) => { const v = points.flatMap((p) => (p[a] === undefined ? [] : [p[a]])); return Math.max(...v) - Math.min(...v); };
  return all.sort((a, b) => span(b) - span(a))[0];
}
/** A beam of length `l` hanging down at 50 %, swung to the side by the value. */
export const beam = (v: number, l: number): [number, number] => { const r = (0.5 - v) * Math.PI; return [Math.round(-Math.sin(r) * l * 10) / 10, Math.round(Math.cos(r) * l * 10) / 10]; };
