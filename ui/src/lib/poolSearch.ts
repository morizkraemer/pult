// Search in pool lists (Pool Display = List): a Pult addition, MA3 pools have none.
import type { Tile } from './types';

/** Every word of `q` must be found: a number matches the object number from its start (2 → 2, 20-29 …),
 *  any word matches inside the name (case and accents ignored). Pure, for tests. */
export function poolMatch(t: Tile, q: string): boolean {
  if (!t.label) return false;
  const norm = (s: string) => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
  const name = norm(t.label);
  const id = String(t.id);
  return norm(q).split(/\s+/).filter(Boolean).every((w) => (/^\d+$/.test(w) && id.startsWith(w)) || name.includes(w));
}
