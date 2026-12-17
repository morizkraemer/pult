// MA3 greys out presets that hold nothing for the current selection: a
// Selective preset only fits the fixtures stored in it, a Global one only
// their fixture type, a Universal one any fixture with the attribute. Mirrors
// the engine's Preset::fits (Preset::resolve gives a selected unit a value),
// including Pult's colour conversion from universal and type data.

import type { FixtureId, Preset, Show } from './types';
import { presetPhaser } from './phaser';
import { fixedLevels } from './presetSteps';
import { fixtureOf, mainOf, parseFid, reachableAttributes } from './fixtureId';
import { CANDIDATES, isColorSource } from './color';

type Vals = Record<string, number> | undefined;

export function presetFits(show: Show, p: Preset, selection: FixtureId[]): boolean {
  if (!selection.length || presetPhaser(p)) return true;
  const f = fixedLevels(p);
  const colour = (v: Vals) => Object.keys(v ?? {}).some(isColorSource);
  const convertible = colour(f.shared) || Object.values(f.types).some(colour);
  for (const id of selection) {
    const attrs = new Set(reachableAttributes(show, id));
    const has = (v: Vals) => Object.keys(v ?? {}).some((a) => attrs.has(a));
    const type = fixtureOf(show, mainOf(id))?.fixture_type ?? '';
    if (has(f.shared) || has(f.types[type])) return true;
    // Selective: data for this fixture, its parent, or (parent selected) its cells.
    for (const [k, v] of Object.entries(f.fixtures)) {
      const f = parseFid(k);
      if (f !== undefined && (f === id || f === mainOf(id) || mainOf(f) === id) && has(v)) return true;
    }
    if (convertible && CANDIDATES.some((a) => attrs.has(a))) return true;
  }
  return false;
}
