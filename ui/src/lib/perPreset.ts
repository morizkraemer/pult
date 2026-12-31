import type { Preset, Show } from './types';

/**
 * `work` done once per preset and rig: a tile's colour and picture cost far more
 * than the rest of the pool, and depend on nothing but the preset, the fixtures
 * and their types. Shows are never changed in place, and unchanged parts of a new
 * one stay the same objects (lib/share), so the object is the key.
 */
export function perPreset<T>(work: (show: Show, p: Preset) => T): (show: Show, p: Preset) => T {
  const kept = new WeakMap<Preset, { fixtures: Show['fixtures']; types: Show['fixture_types']; out: T }>();
  return (show, p) => {
    const k = kept.get(p);
    if (k && k.fixtures === show.fixtures && k.types === show.fixture_types) return k.out;
    const out = work(show, p);
    kept.set(p, { fixtures: show.fixtures, types: show.fixture_types, out });
    return out;
  };
}
