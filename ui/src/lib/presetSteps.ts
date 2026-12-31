// Presets hold their values in steps, like MA3 (model.rs Preset): one step is
// a static preset, more make a phaser. An absolute value set in one step only
// is fixed; set in more steps it moves (phaser.ts movesAbsolute). Each step
// has shared values, values per fixture type and per fixture (MA3 Universal,
// Global, Selective data).

import type { AttributeValues, Phaser, Preset } from './types';
import { attributes, movesAbsolute } from './phaser';

export interface FixedLevels {
  /** MA3 Universal data. */
  shared: AttributeValues;
  /** MA3 Global data, per fixture type. */
  types: Record<string, AttributeValues>;
  /** MA3 Selective data, per unit ("31", "31.2"). */
  fixtures: Record<string, AttributeValues>;
}

const levels = new WeakMap<Preset, FixedLevels>();
/** The preset's fixed values per level (model.rs Preset::fixed_entries).
 * Kept per preset and shared between callers: don't change it. */
export function fixedLevels(p: Preset): FixedLevels {
  let out = levels.get(p);
  if (!out) levels.set(p, (out = readLevels(p)));
  return out;
}

function readLevels(p: Preset): FixedLevels {
  const c = p.content;
  const out: FixedLevels = { shared: {}, types: {}, fixtures: {} };
  // Once per attribute: asking goes through every unit the preset has values for.
  const moved = new Map<string, boolean>();
  const moves = (a: string) => { let m = moved.get(a); if (m === undefined) moved.set(a, (m = movesAbsolute(c, a))); return m; };
  const take = (from: AttributeValues | undefined, into: AttributeValues) => {
    for (const [a, v] of Object.entries(from ?? {})) if (!moves(a) && into[a] === undefined) into[a] = v;
  };
  if (c.mode === 'relative') return out;
  for (const s of c.steps) {
    take(s.values, out.shared);
    for (const [t, v] of Object.entries(s.types ?? {})) take(v, (out.types[t] ??= {}));
    for (const [f, v] of Object.entries(s.fixtures ?? {})) take(v, (out.fixtures[f] ??= {}));
  }
  for (const m of [out.types, out.fixtures]) for (const k of Object.keys(m)) if (!Object.keys(m[k]).length) delete m[k];
  return out;
}

/** Every attribute the preset holds, fixed or moving. */
export const presetAttributes = (p: Preset): string[] => attributes(p.content);

/** True if the preset holds no value at all. */
export const presetIsEmpty = (p: Preset) => presetAttributes(p).length === 0;

/** Content of a static preset: one step with these shared values. */
export const staticContent = (shared: AttributeValues = {}): Phaser => ({ id: 0, name: '', steps: [{ values: shared }], bpm: 60, timing: 2 });

/** Which levels hold fixed values: universal (shared), global (per type), selective (per fixture). */
function levelsHeld(p: Preset): { u: boolean; g: boolean; s: boolean } {
  const f = fixedLevels(p);
  return { u: Object.keys(f.shared).length > 0, g: Object.keys(f.types).length > 0, s: Object.keys(f.fixtures).length > 0 };
}

/** MA3 pool letters: the preset's own mode first, then any other data it
 * holds (U = universal, G = global per type, S = selective per fixture). */
export const presetModes = (p: Preset): { mode: string; data: string } => {
  const h = levelsHeld(p);
  const held = (h.u ? 'U' : '') + (h.g ? 'G' : '') + (h.s ? 'S' : '');
  const mode = presetMode(p)[0].toUpperCase();
  return { mode, data: held.replace(mode, '') };
};

/** The preset's mode; one saved before presets had a mode takes the level
 * its fixed values are on when that is a single one, else selective (as the engine). */
export function presetMode(p: Preset): NonNullable<Preset['mode']> {
  if (p.mode) return p.mode;
  const { u, g, s } = levelsHeld(p);
  return u && !g && !s ? 'universal' : g && !u && !s ? 'global' : 'selective';
}

/** True if the preset has a fixed value for `attr` on any level. */
export function fixedHas(p: Preset, attr: string): boolean {
  const f = fixedLevels(p);
  return f.shared[attr] !== undefined || [f.types, f.fixtures].some((m) => Object.values(m).some((v) => v[attr] !== undefined));
}
