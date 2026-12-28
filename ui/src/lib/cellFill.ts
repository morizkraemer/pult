// Selection grid boxes filled with the light their fixtures give: live colour times brightness.
import { rgbOf, type Rgb } from './color';
import { unitAttributes, unitDefault, withCells } from './fixtureId';
import type { FixtureId, Show } from './types';

type Values = Record<string, Record<string, number>>;
interface Lamp { id: FixtureId; defaults: Record<string, number> }

const LIGHT = /^(Dimmer|Color(R|G|B|W|A|Wheel|\d+|Sub_[CMY]))$/;
// Per show (never changed in place): the fixture and its cells with the light attributes they have.
const cache = new WeakMap<Show, Map<FixtureId, Lamp[]>>();
function lampsOf(show: Show, id: FixtureId): Lamp[] {
  let by = cache.get(show);
  if (!by) cache.set(show, (by = new Map()));
  let out = by.get(id);
  if (!out) {
    out = withCells(show, id).map((u) => ({ id: u, defaults: Object.fromEntries(unitAttributes(show, u).filter((a) => LIGHT.test(a)).map((a) => [a, unitDefault(show, u, a) ?? 0])) }));
    by.set(id, out);
  }
  return out;
}

/** What each lamp of a fixture gives (one per cell with its own light, else one), 0..1 per colour. Attributes nobody set are at their default. */
export function lightsOf(show: Show, id: FixtureId, values: Values | null): Rgb[] {
  const now = (l: Lamp) => { const v = { ...l.defaults, ...values?.[String(l.id)] }; return { rgb: rgbOf(v, { show, id: l.id }), dim: 'Dimmer' in l.defaults ? v.Dimmer : undefined }; };
  const [own, ...cells] = lampsOf(show, id);
  const main = now(own), lit = cells.filter((c) => Object.keys(c.defaults).length);
  return (lit.length ? lit.map(now) : [{ rgb: undefined, dim: undefined }]).map((c) => {
    const rgb = c.rgb ?? main.rgb;
    // No dimmer at all: the colours are the brightness. No light at all (a hazer): dark.
    const level = main.dim === undefined && c.dim === undefined ? (rgb ? 1 : 0) : (main.dim ?? 1) * (c.dim ?? 1);
    return (rgb ?? [1, 1, 1]).map((v) => Math.max(0, Math.min(1, v * level))) as Rgb;
  });
}

/** Text on the fill: '' = the normal colours (dark box), 'lit' = black, 'mid' = white with a dark rim. */
export interface Fill { background: string; text: '' | 'mid' | 'lit' }
export function fillOf(lights: Rgb[]): Fill {
  const bright = lights.map(([r, g, b]) => 0.299 * r + 0.587 * g + 0.114 * b);
  if (Math.max(...lights.flat()) < 0.02) return { background: '', text: '' };
  // Over the box's own dark grey, so a low level still reads as a tint.
  const css = lights.map((l) => { const m = Math.max(...l); return `rgb(${l.map((v) => Math.round(22 * (1 - m) + 255 * v)).join(',')})`; });
  const text = Math.min(...bright) > 0.55 ? 'lit' : Math.max(...bright) < 0.06 ? '' : 'mid';
  if (css.every((c) => c === css[0])) return { background: css[0], text };
  const n = css.length, pc = (i: number) => `${+((i / n) * 100).toFixed(2)}%`;
  return { background: `linear-gradient(90deg,${css.map((c, i) => `${c} ${pc(i)} ${pc(i + 1)}`).join(',')})`, text };
}
