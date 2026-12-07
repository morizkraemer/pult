// Feature groups (MA3's Dimmer / Position / Gobo / Color / Beam / Focus /
// Control) and helpers to read what the programmer holds.

import type { CueLine, PresetKind, Show } from './types';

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

const KNOWN = new Set(FEATURE_GROUPS.flatMap((g) => g.attributes));

/** Short column titles for the fixture sheet. */
export const SHORT: Record<string, string> = {
  Dimmer: 'Dim', Pan: 'Pan', Tilt: 'Tilt', ColorR: 'R', ColorG: 'G', ColorB: 'B', ColorW: 'W',
  ColorA: 'A', ColorUV: 'UV', ColorWheel: 'CWheel', Shutter: 'Shut', Zoom: 'Zoom', Focus: 'Foc',
  Gobo: 'Gobo', GoboRotation: 'GRot', Prism: 'Prism', Iris: 'Iris', Frost: 'Frost', Speed: 'Speed', Control: 'Ctrl',
};

/** Attributes a fixture has, through its type and mode. */
export function fixtureAttributes(show: Show, fixtureId: number): string[] {
  const f = show.fixtures.find((x) => x.id === fixtureId);
  const t = f && show.fixture_types.find((x) => x.id === f.fixture_type);
  const m = t?.modes.find((x) => x.name === f!.mode);
  if (!m) return [];
  const out = m.channels.map((c) => c.attribute);
  if (m.virtual_dimmer && !out.includes('Dimmer')) out.unshift('Dimmer');
  return out;
}

/** Attribute order used for columns and encoders: feature groups first, then the rest. */
export function orderAttributes(attrs: Iterable<string>): string[] {
  const set = new Set(attrs);
  const known = FEATURE_GROUPS.flatMap((g) => g.attributes).filter((a) => set.has(a));
  const other = [...set].filter((a) => !KNOWN.has(a)).sort();
  return [...known, ...other];
}

/** Feature group of an attribute; unknown attributes count as Beam, as in the engine. */
export function groupOf(attr: string): FeatureGroup {
  return FEATURE_GROUPS.find((g) => g.attributes.includes(attr)) ?? BEAM;
}

/** Fixture ids a programmer line touches. */
export function lineFixtures(show: Show, line: CueLine): number[] {
  return 'group' in line.target ? show.groups.find((g) => g.id === (line.target as { group: number }).group)?.fixtures ?? [] : line.target.fixtures;
}

/** Per fixture, the attributes the programmer holds (values or recipe lines). */
export function programmerAttributes(show: Show, lines: CueLine[], values: Record<string, Record<string, number>>): Map<number, Set<string>> {
  const out = new Map<number, Set<string>>();
  const touch = (id: number, a: string) => {
    if (!out.has(id)) out.set(id, new Set());
    out.get(id)!.add(a);
  };
  for (const line of lines) {
    const ids = lineFixtures(show, line);
    let attrs: (id: number) => string[] = () => [];
    if ('preset' in line.content) {
      const p = show.presets.find((x) => x.id === (line.content as { preset: number }).preset);
      if (p) attrs = (id) => {
        const f = show.fixtures.find((x) => x.id === id);
        return [...Object.keys(p.global ?? {}), ...Object.keys((f && p.per_type?.[f.fixture_type]) ?? {}), ...Object.keys(p.per_fixture?.[String(id)] ?? {})];
      };
    } else if ('values' in line.content) {
      const keys = Object.keys(line.content.values);
      attrs = () => keys;
    } else if ('phaser' in line.content) {
      const ph = show.phasers.find((x) => x.id === (line.content as { phaser: number }).phaser);
      const keys = [...new Set(ph?.steps.flatMap((s) => Object.keys(s.values)) ?? [])];
      attrs = () => keys;
    }
    for (const id of ids) {
      const has = new Set(fixtureAttributes(show, id));
      for (const a of attrs(id)) if (has.has(a)) touch(id, a);
    }
  }
  for (const [id, vals] of Object.entries(values)) for (const a of Object.keys(vals)) touch(Number(id), a);
  return out;
}

/** 0..1 → "0".."100", the way MA shows attribute values. */
export const pct = (v: number | undefined) => (v === undefined ? '' : String(Math.round(v * 100)));
