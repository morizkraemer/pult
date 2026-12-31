// Colour across fixture types: mirrors crates/pult-core/src/color.rs and
// Preset::convert_colors in model.rs. A preset holding RGB, CMY or wheel
// values gives units without any of its colour attributes a converted
// colour: their R/G/B (W/A off), else C/M/Y, else the nearest wheel slot.

import { perPreset } from './perPreset';
import { channelOf, rangeAt } from './channels';
import { modeOf, parts, unitAttributes } from './fixtureId';
import type { FixtureId, Mode, Preset, Show } from './types';
import { fixedLevels } from './presetSteps';

export type Rgb = [number, number, number];

export const isColorSource = (a: string) =>
  ['ColorR', 'ColorG', 'ColorB', 'ColorW', 'ColorA', 'ColorWheel'].includes(a) || a.startsWith('ColorSub_');

export const CANDIDATES = ['ColorR', 'ColorG', 'ColorB', 'ColorSub_C', 'ColorSub_M', 'ColorSub_Y', 'ColorWheel'];

export function hexRgb(s: string | undefined): Rgb | undefined {
  const m = /^#([0-9a-f]{6})$/i.exec(s?.trim() ?? '');
  if (!m) return undefined;
  const n = parseInt(m[1], 16);
  return [(n >> 16) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255];
}

/** The colour a set of values shows. With a unit, wheel values show their
 *  slot colour; the first wheel (`ColorWheel`) and every further wheel
 *  (`Color2`, `Color3` …) multiply, like light through both wheels. */
export function rgbOf(vals: Record<string, number>, wheel?: { show: Show; id: FixtureId }): Rgb | undefined {
  let base: Rgb | undefined;
  const add = ['ColorR', 'ColorG', 'ColorB', 'ColorW', 'ColorA'].map((a) => vals[a]);
  const cmy = ['C', 'M', 'Y'].map((c) => vals[`ColorSub_${c}`]);
  if (add.some((v) => v !== undefined)) {
    const [r, g, b, w, a] = add.map((v) => v ?? 0);
    base = [Math.min(1, r + w + a), Math.min(1, g + w + 0.5 * a), Math.min(1, b + w)];
  } else if (cmy.some((v) => v !== undefined)) base = cmy.map((v) => 1 - (v ?? 0)) as Rgb;
  if (!wheel) return base;
  const wheels = Object.keys(vals).filter((a) => a === 'ColorWheel' || /^Color\d+$/.test(a)).sort();
  for (const a of wheels) {
    const c = hexRgb(rangeAt(channelOf(wheel.show, wheel.id, a), vals[a])?.color);
    if (c) base = (base ?? [1, 1, 1]).map((v, i) => v * c[i]) as Rgb;
  }
  return base;
}

/** First unit in the show that has one of `attrs` (for slot colours of a shared value). */
export function unitWith(show: Show, attrs: string[]): FixtureId | undefined {
  for (const f of show.fixtures) {
    const ids: FixtureId[] = [f.id, ...((modeOf(show, f.id)?.channels ?? []).map((c) => c.cell ?? 0).filter((c, i, a) => c && a.indexOf(c) === i).map((c) => `${f.id}.${c}`))];
    for (const id of ids) if (unitAttributes(show, id).some((a) => attrs.includes(a))) return id;
  }
  return undefined;
}

/** Attributes a converted colour lands on for one unit. */
export function convertTargets(show: Show, id: FixtureId): string[] {
  const has = new Set(unitAttributes(show, id));
  const m: Mode | undefined = modeOf(show, parts(id).fixture);
  const wheel = m?.channels.find((c) => (c.cell ?? 0) === parts(id).cell && c.attribute === 'ColorWheel');
  // A mixing unit with a wheel gets the wheel on Open too (color.rs open_slot).
  const open = wheel?.ranges?.some((r) => hexRgb(r.color)?.every((v) => v === 1) || r.name.trim().toLowerCase() === 'open')
    ? ['ColorWheel'] : [];
  const rgb = ['ColorR', 'ColorG', 'ColorB'].filter((a) => has.has(a));
  if (rgb.length) return [...rgb, ...['ColorW', 'ColorA'].filter((a) => has.has(a)), ...open];
  const cmy = ['C', 'M', 'Y'].map((c) => `ColorSub_${c}`).filter((a) => has.has(a));
  if (cmy.length) return [...cmy, ...open];
  return wheel?.ranges?.some((r) => r.color) ? ['ColorWheel'] : [];
}

/** Swatch colour of a preset: its shared fixed values, else any type or fixture level. */
export const presetColor = perPreset((show, p): string | undefined => {
  const firstOfType = (t: string) => show.fixtures.find((f) => f.fixture_type === t)?.id;
  const f = fixedLevels(p);
  const sharedUnit = unitWith(show, Object.keys(f.shared).filter((a) => a === 'ColorWheel' || /^Color\d+$/.test(a)));
  let rgb = rgbOf(f.shared, sharedUnit === undefined ? undefined : { show, id: sharedUnit });
  // Up to the first level with a colour: a preset can hold values for hundreds of units.
  for (const [t, v] of rgb ? [] : Object.entries(f.types)) {
    const id = firstOfType(t);
    if ((rgb = rgbOf(v, id === undefined ? undefined : { show, id }))) break;
  }
  for (const [id, v] of rgb ? [] : Object.entries(f.fixtures)) if ((rgb = rgbOf(v, { show, id: /\./.test(id) ? id : Number(id) }))) break;
  if (!rgb) return undefined;
  const c = (v: number) => Math.round(v * 255);
  return `rgb(${c(rgb[0])},${c(rgb[1])},${c(rgb[2])})`;
});
