// Feature groups (MA3's Dimmer / Position / Gobo / Color / Beam / Focus /
// Control) and helpers to read what the programmer holds.

import type { CueLine, FixtureId, PresetKind, Show } from './types';
import { expandUnits, fixtureOf, mainOf, parseFid, reachableAttributes } from './fixtureId';
import { CANDIDATES, convertTargets, isColorSource } from './color';
import { fixedLevels } from './presetSteps';
import { attributes, movesAbsolute, presetPhaser } from './phaser';

export interface FeatureGroup { name: string; kind: PresetKind; attributes: string[] }

// Same families as the engine's Attribute::family(): anything unknown is Beam.
export const FEATURE_GROUPS: FeatureGroup[] = [
  { name: 'Dimmer', kind: 'dimmer', attributes: ['Dimmer'] },
  { name: 'Position', kind: 'position', attributes: ['Pan', 'Tilt'] },
  { name: 'Gobo', kind: 'gobo', attributes: ['Gobo', 'GoboRotation'] },
  { name: 'Color', kind: 'color', attributes: ['ColorR', 'ColorG', 'ColorB', 'ColorW', 'ColorA', 'ColorUV', 'ColorWheel'] },
  { name: 'Beam', kind: 'beam', attributes: ['Shutter', 'Prism', 'Iris', 'Frost', 'Speed'] },
  { name: 'Focus', kind: 'focus', attributes: ['Zoom', 'Focus'] },
  { name: 'Control', kind: 'control', attributes: ['Control'] },
];
const BEAM = FEATURE_GROUPS[4];


/** Short column titles for the fixture sheet. */
export const SHORT: Record<string, string> = {
  Dimmer: 'Dim', Pan: 'Pan', Tilt: 'Tilt', ColorR: 'R', ColorG: 'G', ColorB: 'B', ColorW: 'W',
  ColorA: 'A', ColorUV: 'UV', ColorWheel: 'CWheel', Shutter: 'Shut', Zoom: 'Zoom', Focus: 'Foc',
  Gobo: 'Gobo', GoboRotation: 'GRot', Prism: 'Prism', Iris: 'Iris', Frost: 'Frost', Speed: 'Speed', Control: 'Ctrl',
  ColorAdd_GY: 'Lime', ColorSub_C: 'C', ColorSub_M: 'M', ColorSub_Y: 'Y', CTC: 'CTC', CTO: 'CTO', CTB: 'CTB', Gobo2: 'Gobo2', Color2: 'CWheel2',
  PositionMSpeed: 'PTSpd', Prism1PosRotate: 'PrRot',
};

/** Attributes reachable through an id: a fixture's own and its cells', or
 * one cell's (see lib/fixtureId.ts for the per-unit versions). */
export function fixtureAttributes(show: Show, id: FixtureId): string[] {
  return reachableAttributes(show, id);
}

/** Attribute order used for columns and encoders: by feature group, the
 * named attributes first in their listed order, then the rest by name. */
export function orderAttributes(attrs: Iterable<string>): string[] {
  const rank = (a: string) => {
    const g = FEATURE_GROUPS.indexOf(groupOf(a));
    const i = FEATURE_GROUPS[g].attributes.indexOf(a);
    return [g, i < 0 ? 999 : i] as const;
  };
  return [...new Set(attrs)].sort((a, b) => {
    const [ga, ia] = rank(a), [gb, ib] = rank(b);
    return ga - gb || ia - ib || a.localeCompare(b);
  });
}

const COLOR_PREFIXES = ['ColorSub_', 'ColorAdd_', 'ColorMix', 'CTC', 'CTO', 'CTB', 'ColorMacro'];

/** Feature group of an attribute, by the engine's rules (Attribute::family):
 * colour-mixing and colour-temperature names are Color, Gobo* is Gobo,
 * anything else unknown is Beam. */
export function groupOf(attr: string): FeatureGroup {
  const g = FEATURE_GROUPS.find((x) => x.attributes.includes(attr));
  if (g) return g;
  if (COLOR_PREFIXES.some((p) => attr.startsWith(p)) || /^Color\d/.test(attr)) return FEATURE_GROUPS[3];
  if (attr.startsWith('Gobo')) return FEATURE_GROUPS[2];
  return BEAM;
}

/** Fixture ids a programmer line targets (fixtures or cells, as stored). */
export function lineFixtures(show: Show, line: CueLine): FixtureId[] {
  return 'group' in line.target ? show.groups.find((g) => g.id === (line.target as { group: number }).group)?.fixtures ?? [] : line.target.fixtures;
}

/** Per unit (fixture or cell), the attributes the programmer holds (values
 * or recipe lines), after the engine's cell rules. */
export function programmerAttributes(show: Show, lines: CueLine[], values: Record<string, Record<string, number>>): Map<FixtureId, Set<string>> {
  const out = new Map<FixtureId, Set<string>>();
  const touch = (id: FixtureId, a: string) => {
    if (!out.has(id)) out.set(id, new Set());
    out.get(id)!.add(a);
  };
  for (const line of lines) {
    const ids = lineFixtures(show, line);
    let attrs: string[] = [];
    // Preset: the unit must get a value at some level (engine Preset::value_for).
    let gives: (id: FixtureId, a: string) => boolean = () => true;
    if ('preset' in line.content) {
      const p = show.presets.find((x) => x.id === (line.content as { preset: number }).preset);
      if (p) {
        const ph = presetPhaser(p);
        const moving = new Set(ph ? attributes(ph).filter((a) => movesAbsolute(ph, a)) : []);
        const f = fixedLevels(p);
        attrs = [...new Set([...Object.keys(f.shared), ...Object.values(f.types).flatMap(Object.keys), ...Object.values(f.fixtures).flatMap(Object.keys), ...moving])];
        gives = (id, a) => {
          if (moving.has(a)) return true;
          const type = fixtureOf(show, mainOf(id))?.fixture_type ?? '';
          return a in f.shared || a in (f.types[type] ?? {}) || a in (f.fixtures[String(id)] ?? {}) || a in (f.fixtures[String(mainOf(id))] ?? {});
        };
      }
    } else if ('values' in line.content) {
      attrs = Object.keys(line.content.values);
    } else if ('release' in line.content) {
      const r = line.content.release;
      attrs = r.length ? r : [...new Set(ids.flatMap((id) => fixtureAttributes(show, id)))];
    } else if ('phaser' in line.content) {
      attrs = [...new Set(line.content.phaser.steps.flatMap((s) => [...Object.keys(s.values), ...Object.values(s.fixtures ?? {}).flatMap(Object.keys)]))];
    }
    const lineTouched = new Map<FixtureId, Set<string>>();
    for (const a of attrs) for (const id of expandUnits(show, ids, a)) if (gives(id, a)) {
      touch(id, a);
      if (!lineTouched.has(id)) lineTouched.set(id, new Set());
      lineTouched.get(id)!.add(a);
    }
    // Colour converted for units the preset holds no colour for (lib/color).
    if ('preset' in line.content && attrs.some(isColorSource)) {
      const units = new Set(CANDIDATES.flatMap((a) => expandUnits(show, ids, a)));
      for (const id of units) {
        if ([...(lineTouched.get(id) ?? [])].some(isColorSource)) continue;
        for (const a of convertTargets(show, id)) touch(id, a);
      }
    }
  }
  for (const [id, vals] of Object.entries(values)) {
    const u = parseFid(id);
    if (u !== undefined) for (const a of Object.keys(vals)) touch(u, a);
  }
  return out;
}

/** 0..1 → "0".."100", the way MA shows attribute values. */
export const pct = (v: number | undefined) => (v === undefined ? '' : String(Math.round(v * 100)));
