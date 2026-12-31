// MA3 greys out presets that hold nothing for the current selection: a
// Selective preset only fits the fixtures stored in it, a Global one only
// their fixture type, a Universal one any fixture with the attribute. Mirrors
// the engine's Preset::fits (Preset::resolve gives a selected unit a value),
// including Pult's colour conversion from universal and type data.

import type { FixtureId, Preset, Show } from './types';
import { presetPhaser } from './phaser';
import { fixedLevels } from './presetSteps';
import { fixtureOf, mainOf, parseFid, reachable, withCells } from './fixtureId';
import { CANDIDATES, isColorSource } from './color';

type Vals = Record<string, number> | undefined;

/** What a preset holds, sorted once for quick answers: which attributes per level, stored units by fixture. */
type Holds = { moves: boolean; shared: string[]; types: Map<string, string[]>; units: Map<number, [FixtureId, string[]][]>; converts: boolean };
const kept = new WeakMap<Preset, Holds>();
function holds(p: Preset): Holds {
  let h = kept.get(p);
  if (h) return h;
  const f = fixedLevels(p), units: Holds['units'] = new Map();
  for (const [k, v] of Object.entries(f.fixtures)) {
    const id = parseFid(k);
    if (id === undefined) continue;
    const at = units.get(mainOf(id));
    if (at) at.push([id, Object.keys(v)]); else units.set(mainOf(id), [[id, Object.keys(v)]]);
  }
  const shared = Object.keys(f.shared), types = new Map(Object.entries(f.types).map(([t, v]) => [t, Object.keys(v)]));
  h = { moves: !!presetPhaser(p), shared, types, units, converts: [shared, ...types.values()].some((l) => l.some(isColorSource)) };
  kept.set(p, h);
  return h;
}

export function presetFits(show: Show, p: Preset, selection: FixtureId[]): boolean {
  if (!selection.length) return true;
  const h = holds(p);
  if (h.moves) return true;
  for (const id of selection) {
    const attrs = reachable(show, id), main = mainOf(id);
    const has = (l: string[] | undefined) => !!l?.some((a) => attrs.has(a));
    if (has(h.shared) || has(h.types.get(fixtureOf(show, main)?.fixture_type ?? ''))) return true;
    // Selective: data for this fixture, its parent, or (parent selected) its cells.
    if (h.units.get(main)?.some(([u, l]) => (u === id || u === main || id === main) && has(l))) return true;
    if (h.converts && CANDIDATES.some((a) => attrs.has(a))) return true;
  }
  return false;
}

/** The fixtures MA3's SelFix picks for a preset: the ones its values are stored for, and for shared
 * or per-type values every fixture that has the attribute. */
export function presetFixtures(show: Show, p: Preset): FixtureId[] {
  const out = new Set<FixtureId>();
  for (const s of p.content.steps) for (const [k, v] of Object.entries(s.fixtures ?? {})) {
    const id = parseFid(k);
    if (id !== undefined && fixtureOf(show, mainOf(id)) && Object.keys(v).length) out.add(id);
  }
  const { fixtures: _, ...levels } = fixedLevels(p);
  const colour = [levels.shared, ...Object.values(levels.types)].some((v) => Object.keys(v).some(isColorSource));
  for (const f of show.fixtures) {
    const attrs = reachable(show, f.id);
    const has = (v: Vals) => Object.keys(v ?? {}).some((a) => attrs.has(a));
    if (p.content.steps.some((s) => has(s.values) || has(s.relative) || has(s.types?.[f.fixture_type]))
      || (colour && CANDIDATES.some((a) => attrs.has(a)))) out.add(f.id);
  }
  // Fixtures in number order; one whose cells are all in goes in whole (else its cells stay cells).
  return show.fixtures.map((f) => f.id).sort((a, b) => a - b).flatMap((id) => {
    const cells = withCells(show, id).filter((c) => c !== id);
    if (out.has(id) || (cells.length && cells.every((c) => out.has(c)))) return [id];
    return cells.filter((c) => out.has(c));
  });
}
