// The picture in the middle of a preset tile (MA3 draws one on every preset
// pool object: a colour disc, a gobo, a white/black disc for a dimmer phaser).
// Pult draws what the phaser does over one cycle, so Soft and Snap look different.
// Everything is in a 0..100 box; the tile scales it to fit.

import type { FixtureId, Phaser, Preset, Show } from './types';
import { isIntensity, layerValue, moving, presetPhaser } from './phaser';
import { perPreset } from './perPreset';
import { fixedLevels } from './presetSteps';
import { presetColor, rgbOf, unitWith } from './color';
import { isRange, rangePicture } from './presetRange';
import { channelOf, rangeAt } from './channels';

export type Picture =
  /** Dimmer: white under the curve, dark above (a static level is a flat line). */
  | { kind: 'dimmer'; fill: string; level: number }
  /** Colour: one colour (static) or vertical bands through the cycle. */
  | { kind: 'color'; bands: string[] }
  /** Position phaser: the Pan/Tilt path, `start` = step 1. */
  | { kind: 'path'; d: string; start: [number, number] }
  /** Any other attribute: its curve as a line. */
  | { kind: 'curve'; d: string }
  /** Gobo: the wheel slot's picture from the fixture file, lit in the
   *  preset's colour (white without one). */
  | { kind: 'gobo'; src: string; tint: string };

const N = 48;
const xs = Array.from({ length: N + 1 }, (_, i) => i / N);
const r1 = (v: number) => Math.round(v * 10) / 10;

/** Absolute + relative value of `attr` at cycle position `x` (missing layer = 0). */
function both(p: Phaser, attr: string, x: number): number | undefined {
  const a = layerValue(p, attr, x, false), r = layerValue(p, attr, x, true);
  return a === undefined && r === undefined ? undefined : (a ?? 0) + (r ?? 0);
}

/** First fixed value of `attr` on any level. */
function staticValue(p: Preset, attr: string): number | undefined {
  const f = fixedLevels(p);
  const layers = [f.shared, ...Object.values(f.types), ...Object.values(f.fixtures)];
  for (const l of layers) if (l && l[attr] !== undefined) return l[attr];
  return undefined;
}

// The disc is the circle of radius 50 around (50, 50): a curve spans its width,
// value 0 at the bottom, 1 at the top.
const curvePoints = (f: (x: number) => number) => xs.map((x) => [r1(x * 100), r1(100 - Math.max(0, Math.min(1, f(x))) * 100)] as const);

const isGobo = (a: string) => /^Gobo\d*$/.test(a);

/** Picture of the first gobo wheel slot the preset's fixed values pick
 *  (shared values look it up on the first fixture that has the wheel). */
export function goboImage(show: Show, p: Preset): string | undefined {
  const f = fixedLevels(p);
  const look = (vals: Record<string, number>, unit: (a: string) => FixtureId | undefined) => {
    for (const [a, v] of Object.entries(vals)) {
      if (!isGobo(a)) continue;
      const id = unit(a);
      const img = id === undefined ? undefined : rangeAt(channelOf(show, id, a), v)?.image;
      if (img) return img;
    }
    return undefined;
  };
  const firstOfType = (t: string) => show.fixtures.find((x) => x.fixture_type === t)?.id;
  return look(f.shared, (a) => unitWith(show, [a]))
    ?? Object.entries(f.types).map(([t, v]) => look(v, () => firstOfType(t))).find(Boolean)
    ?? Object.entries(f.fixtures).map(([id, v]) => look(v, () => (/\./.test(id) ? id : Number(id)))).find(Boolean);
}

/** The Pan / Tilt path of a phaser over one cycle. */
export function pathPicture(ph: Phaser): Picture {
  const pts = xs.map((x) => [both(ph, 'Pan', x) ?? 0, both(ph, 'Tilt', x) ?? 0]);
  const [x0, x1] = [Math.min(...pts.map((q) => q[0])), Math.max(...pts.map((q) => q[0]))];
  const [y0, y1] = [Math.min(...pts.map((q) => q[1])), Math.max(...pts.map((q) => q[1]))];
  // Same scale on both axes (a circle stays round), fitted inside the disc.
  const span = Math.max(x1 - x0, y1 - y0) || 1;
  const k = 58 / span, cx = (x0 + x1) / 2, cy = (y0 + y1) / 2;
  const at = (q: number[]): [number, number] => [r1(50 + (q[0] - cx) * k), r1(50 - (q[1] - cy) * k)];
  const d = pts.map((q, i) => `${i ? 'L' : 'M'}${at(q).join(' ')}`).join('');
  return { kind: 'path', d, start: at(pts[0]) };
}

export const presetPicture = perPreset((show, p): Picture | undefined => {
  if (isRange(p)) return rangePicture(show, p);
  const ph = presetPhaser(p);
  if (!ph) {
    const dim = staticValue(p, 'Dimmer');
    const col = presetColor(show, p);
    const gobo = goboImage(show, p);
    if (gobo) return { kind: 'gobo', src: gobo, tint: col ?? '#ffffff' };
    if (col) return { kind: 'color', bands: [col] };
    if (dim !== undefined) return { kind: 'dimmer', fill: `M0 ${r1(100 - dim * 100)} H100 V100 H0 Z`, level: dim };
    return undefined;
  }
  // What the phaser moves; fixed values (one step) do not draw.
  const attrs = moving(ph);
  if (attrs.includes('Pan') || attrs.includes('Tilt')) {
    return pathPicture(ph);
  }
  const color = attrs.filter((a) => a.startsWith('Color'));
  if (color.length) {
    // Wheel values need a unit's slot colours (else every band is grey).
    const unit = unitWith(show, color.filter((a) => a === 'ColorWheel' || /^Color\d+$/.test(a)));
    const bands = xs.slice(0, N).map((x) => {
      const vals = Object.fromEntries(color.flatMap((a) => { const v = both(ph, a, x); return v === undefined ? [] : [[a, v]]; }));
      const rgb = rgbOf(vals, unit === undefined ? undefined : { show, id: unit });
      const c = (v: number) => Math.round(Math.max(0, Math.min(1, v)) * 255);
      return rgb ? `rgb(${c(rgb[0])},${c(rgb[1])},${c(rgb[2])})` : '#555';
    });
    return { kind: 'color', bands };
  }
  const dim = attrs.find(isIntensity);
  if (dim) {
    const pts = curvePoints((x) => both(ph, dim, x) ?? 0);
    const max = Math.max(...xs.map((x) => both(ph, dim, x) ?? 0));
    return { kind: 'dimmer', fill: `M0 100 ${pts.map((q) => `L${q[0]} ${q[1]}`).join('')} L100 100 Z`, level: max };
  }
  const a = attrs[0];
  if (!a) return undefined;
  const vals = xs.map((x) => both(ph, a, x) ?? 0);
  const lo = Math.min(...vals), hi = Math.max(...vals), span = hi - lo || 1;
  const pts = curvePoints((x) => 0.2 + 0.6 * ((both(ph, a, x) ?? 0) - lo) / span);
  return { kind: 'curve', d: pts.map((q, i) => `${i ? 'L' : 'M'}${q[0]} ${q[1]}`).join('') };
});
