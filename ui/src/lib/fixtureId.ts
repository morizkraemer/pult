// MA3-style fixture ids: 301 is a fixture, "301.3" is cell (sub-fixture) 3
// of fixture 301. Mirrors crates/pult-core/src/fixture_id.rs and the unit
// rules of Show::unit / Show::expand in model.rs: keep them in step.
//
// On the wire a fixture is a number and a cell a string, and that is also
// the canonical form here, so ids compare with === and work in Sets. Map
// keys (snapshot values, presets) are the same text: "301", "301.3".

import type { FixtureId, Mode, Show } from './types';

export function parts(id: FixtureId): { fixture: number; cell: number } {
  if (typeof id === 'number') return { fixture: id, cell: 0 };
  const [f, c] = id.split('.');
  return { fixture: parseInt(f), cell: c ? parseInt(c) : 0 };
}

/** Canonical id: a number for a fixture, "f.c" for a cell. */
export const fid = (fixture: number, cell = 0): FixtureId => (cell ? `${fixture}.${cell}` : fixture);

/** "301" → 301, "301.3" → "301.3", 7 → 7; undefined if it is not an id. */
export function parseFid(text: string | number): FixtureId | undefined {
  if (typeof text === 'number') return Number.isInteger(text) && text >= 0 ? text : undefined;
  const m = /^(\d+)(?:\.(\d+))?$/.exec(text.trim());
  if (!m) return undefined;
  return fid(parseInt(m[1]), m[2] ? parseInt(m[2]) : 0);
}

export const mainOf = (id: FixtureId): number => parts(id).fixture;
export const isCell = (id: FixtureId) => parts(id).cell !== 0;

/** Sort order: 301, 301.1, 301.2 … 301.10, 302. */
export function cmpFid(a: FixtureId, b: FixtureId) {
  const x = parts(a), y = parts(b);
  return x.fixture - y.fixture || x.cell - y.cell;
}

export function cellCount(m: Mode | undefined): number {
  return Math.max(0, ...(m?.channels ?? []).map((c) => c.cell ?? 0));
}

export function modeOf(show: Show, fixture: number): Mode | undefined {
  const f = show.fixtures.find((x) => x.id === fixture);
  return f && show.fixture_types.find((t) => t.id === f.fixture_type)?.modes.find((m) => m.name === f.mode);
}

function virtualDimmer(m: Mode, cell: number) {
  if (!m.virtual_dimmer) return false;
  const own = m.channels.filter((c) => (c.cell ?? 0) === cell);
  if (own.some((c) => c.attribute === 'Dimmer')) return false;
  return cellCount(m) === 0 || own.some((c) => /^Color(R|G|B|W|A|UV)$/.test(c.attribute));
}

/** Attributes of one unit (the fixture itself, or one cell), channel order. */
export function unitAttributes(show: Show, id: FixtureId): string[] {
  const { fixture, cell } = parts(id);
  const m = modeOf(show, fixture);
  if (!m || cell > cellCount(m)) return [];
  const out = virtualDimmer(m, cell) ? ['Dimmer'] : [];
  for (const c of m.channels) if ((c.cell ?? 0) === cell && !out.includes(c.attribute)) out.push(c.attribute);
  return out;
}

/** Default (channel default) of an attribute on one unit. */
export function unitDefault(show: Show, id: FixtureId, attr: string): number | undefined {
  const { fixture, cell } = parts(id);
  return modeOf(show, fixture)?.channels.find((c) => (c.cell ?? 0) === cell && c.attribute === attr)?.default;
}

/** Whether the id names something in the show (fixture or existing cell). */
export function unitExists(show: Show, id: FixtureId): boolean {
  const { fixture, cell } = parts(id);
  if (!cell) return show.fixtures.some((f) => f.id === fixture);
  return cell <= cellCount(modeOf(show, fixture));
}

/** The fixture and its cells: 301 → 301, 301.1 … 301.n. A cell is itself. */
export function withCells(show: Show, id: FixtureId): FixtureId[] {
  const { fixture, cell } = parts(id);
  if (cell) return [id];
  const n = cellCount(modeOf(show, fixture));
  return [fixture, ...Array.from({ length: n }, (_, i) => fid(fixture, i + 1))];
}

/** Units an attribute lands on when given to `ids` (engine Show::expand):
 * a fixture takes it itself if it has it, else its cells that have it. */
export function expandUnits(show: Show, ids: FixtureId[], attr: string): FixtureId[] {
  const out: FixtureId[] = [];
  const push = (x: FixtureId) => { if (!out.includes(x)) out.push(x); };
  for (const id of ids) {
    if (unitAttributes(show, id).includes(attr)) { push(id); continue; }
    if (isCell(id)) continue;
    for (const c of withCells(show, id).slice(1)) if (unitAttributes(show, c).includes(attr)) push(c);
  }
  return out;
}

/** Attributes reachable through an id: its own, and for a fixture also its cells'. */
export function reachableAttributes(show: Show, id: FixtureId): string[] {
  const out = new Set<string>();
  for (const u of withCells(show, id)) for (const a of unitAttributes(show, u)) out.add(a);
  return [...out];
}

/** Compact text for a list of ids: "301", "1 thru 4", "301.1 thru 301.10", "5 fixtures". */
export function rangeText(ids: FixtureId[]): string {
  if (ids.length === 1) return String(ids[0]);
  const ps = ids.map(parts);
  const step = ps.every((p, i) => i === 0 || (p.fixture === ps[i - 1].fixture && p.cell === ps[i - 1].cell + 1 && p.cell > 1)
    || (p.cell === 0 && ps[i - 1].cell === 0 && p.fixture === ps[i - 1].fixture + 1));
  return step ? `${ids[0]} thru ${ids[ids.length - 1]}` : `${ids.length} fixtures`;
}
