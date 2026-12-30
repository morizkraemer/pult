// Range presets (MA3 calls it MAgic): a preset made of a few points; the
// fixtures between them get the values in between, however many there are.
// Mirrors range.rs: a point links a preset per feature group (`from`) or holds
// its own values, and `step` always has the values (the engine copies linked ones).
import { places, row } from './matricks';
import { movesAbsolute } from './phaser';
import { fixedLevels } from './presetSteps';
import { rgbOf, unitWith } from './color';
import { fixtureOf, mainOf, parseFid } from './fixtureId';
import { groupOf } from './attributes';
import type { Picture } from './presetPicture';
import type { AttributeValues, FixtureId, Matricks, PhaserStep, Preset, PresetKind, PresetRange, RangePoint, Show } from './types';

export const isRange = (p: Preset | undefined) => !!p?.range?.on;

/** One set of values from a step's levels: the shared ones win, else its first type's or fixture's. */
const flat = (s: Pick<PhaserStep, 'values' | 'types' | 'fixtures'>): AttributeValues =>
  Object.assign({}, Object.values(s.fixtures ?? {})[0], Object.values(s.types ?? {})[0], s.values);
export const pointValues = (q: RangePoint): AttributeValues => flat(q.step);

/** The values of one feature group in a point; undefined = it runs through. */
export function partValues(q: RangePoint, kind: PresetKind): AttributeValues | undefined {
  const own = Object.entries(pointValues(q)).filter(([a]) => groupOf(a).kind === kind);
  return own.length || q.from?.[kind] !== undefined ? Object.fromEntries(own) : undefined;
}

/** The point with one feature group set: a preset (id), own values, or nothing (null). */
export function setPart(q: RangePoint, kind: PresetKind, to: number | AttributeValues | null): RangePoint {
  const rest = (v: AttributeValues | undefined) => Object.fromEntries(Object.entries(v ?? {}).filter(([a]) => groupOf(a).kind !== kind));
  const level = (m: Record<string, AttributeValues> | undefined) => Object.fromEntries(Object.entries(m ?? {}).map(([k, v]) => [k, rest(v)]));
  const { [kind]: _, ...from } = q.from ?? {};
  return {
    from: typeof to === 'number' ? { ...from, [kind]: to } : from,
    step: { ...q.step, values: { ...rest(q.step.values), ...(typeof to === 'object' ? to : {}) }, types: level(q.step.types), fixtures: level(q.step.fixtures) },
  };
}
export const emptyPoint = (): RangePoint => ({ step: { values: {} } });

/** The range a preset starts with: its points from before, else what it holds now as the first point. */
export function startRange(p: Preset, follows?: Preset): PresetRange {
  if (follows?.range?.on) return { ...follows.range };
  if (p.range?.points.length) return { on: true, points: p.range.points };
  if (follows && follows.kind !== 'all') return { on: true, points: [setPart(emptyPoint(), follows.kind, follows.id)] };
  const f = fixedLevels(p);
  const first: RangePoint = { step: { values: f.shared, types: f.types, fixtures: f.fixtures } };
  return { on: true, points: Object.keys(pointValues(first)).length ? [first] : [] };
}

/** Nothing sensible between two values (a wheel slot): the nearest point's (range.rs stepped). */
const stepped = (a: string) => a === 'ColorWheel' || a === 'Control' || /^(Gobo\d*|Color\d+|ColorMacro.*)$/.test(a);

/** Values at place `t` (0 = first point, 1 = last). An attribute some points
 *  leave out runs between the points that have it. */
export function valuesAt(points: AttributeValues[], t: number): AttributeValues {
  const out: AttributeValues = {}, n = points.length - 1;
  for (const a of new Set(points.flatMap((p) => Object.keys(p)))) {
    const has = points.flatMap((p, i) => (p[a] === undefined ? [] : [[n ? i / n : 0, p[a]] as const]));
    const hi = has.find((h) => h[0] >= t) ?? has[has.length - 1], lo = [...has].reverse().find((h) => h[0] <= t) ?? has[0];
    const k = hi[0] === lo[0] ? 0 : (t - lo[0]) / (hi[0] - lo[0]);
    out[a] = stepped(a) ? (k <= 0.5 ? lo[1] : hi[1]) : lo[1] + (hi[1] - lo[1]) * k;
  }
  return out;
}
/** What each of `n` fixtures in a row gets, with the preset's own MAtricks. */
export const spreadOver = (points: AttributeValues[], m: Matricks, n: number): AttributeValues[] => places(m, row(n)).map(([x]) => valuesAt(points, x.t));

const isWheel = (a: string) => a === 'ColorWheel' || /^Color\d+$/.test(a);
/** The unit the pictures are drawn for: wheel values only mean a colour on a fixture. One that
 *  most points hold values for, else the first of a stored type, else any with the wheel. */
export function rangeUnit(show: Show, points: RangePoint[]): FixtureId | undefined {
  const count = new Map<string, number>();
  for (const q of points) for (const id of Object.keys(q.step.fixtures ?? {})) count.set(id, (count.get(id) ?? 0) + 1);
  let best: string | undefined;
  for (const [id, n] of count) if (best === undefined || n > count.get(best)!) best = id;
  if (best !== undefined) return parseFid(best);
  const type = points.flatMap((q) => Object.keys(q.step.types ?? {}))[0];
  const wheels = [...new Set(points.flatMap((q) => Object.keys(pointValues(q)).filter(isWheel)))];
  return (type === undefined ? undefined : show.fixtures.find((f) => f.fixture_type === type)?.id) ?? (wheels.length ? unitWith(show, wheels) : undefined);
}
/** What a point gives that unit (its own values win over its type's and the shared ones, as in the engine). */
export function unitValues(show: Show, q: RangePoint, id: FixtureId | undefined): AttributeValues {
  if (id === undefined) return pointValues(q);
  const { values, types, fixtures } = q.step, main = mainOf(id);
  const v = { ...values, ...types?.[fixtureOf(show, main)?.fixture_type ?? ''], ...fixtures?.[String(main)], ...fixtures?.[String(id)] };
  return Object.keys(v).length ? v : pointValues(q);
}
export const css = (v: AttributeValues, show: Show, id: FixtureId | undefined): string | undefined => { const c = rgbOf(v, id === undefined ? undefined : { show, id }); return c && `rgb(${c.map((x) => Math.round(x * 255)).join(',')})`; };

/** The tile picture: the run of colours, beams fanned out, or a level curve. */
export function rangePicture(show: Show, p: Preset): Picture | undefined {
  const points = p.range!.points, unit = rangeUnit(show, points);
  const vals = points.map((q) => unitValues(show, q, unit)).filter((v) => Object.keys(v).length);
  if (!vals.length) return undefined;
  const steps = Array.from({ length: 24 }, (_, i) => valuesAt(vals, i / 23));
  const bands = steps.map((v) => css(v, show, unit));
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
/** A preset a point can take: plain values, no phaser and no range. */
export const canLink = (x: Preset) => !isRange(x) && !Object.keys(flat(x.content.steps[0])).some((a) => movesAbsolute(x.content, a)) && x.content.steps.length === 1;
