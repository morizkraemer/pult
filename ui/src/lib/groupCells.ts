// What a tap does to a group's fixtures when they have sub-fixtures (cells).
// A group holds whole fixtures (301, one element: its cells share a phase)
// or single cells (301.3, an element each), never both of one fixture.
// Pure functions, tested in groupCells.test.ts.
import { isCell, mainOf, withCells } from './fixtureId';
import type { FixtureId, Group, Show } from './types';

type Members = Pick<Group, 'fixtures' | 'grid'>;

/** The ids are in the group, a cell also when its whole fixture is. */
export const holds = (inside: ReadonlySet<FixtureId>, f: FixtureId) => inside.has(f) || (isCell(f) && inside.has(mainOf(f)));

/** Builds the group from id lists: every id of `to(member)` takes that member's place in order and grid; `add` goes to the end of the first row. */
function rebuild(g: Members, to: (f: FixtureId) => FixtureId[], add: FixtureId[] = []): Members {
  const old = g.grid ?? [];
  const fixtures: FixtureId[] = [], grid: NonNullable<Group['grid']> = [];
  g.fixtures.forEach((f, i) => { for (const x of to(f)) { fixtures.push(x); grid.push(old[i] ?? [i, 0]); } });
  let end = Math.max(-1, ...old.map((c) => c[0]));
  for (const f of add) { fixtures.push(f); grid.push([++end, 0]); }
  return { fixtures, grid: old.length ? grid : [] };
}

/** Takes ids out. A cell of a whole fixture leaves the fixture's other cells in its place. */
export function takeOut(show: Show, g: Members, ids: FixtureId[]): Members {
  const out = new Set(ids);
  return rebuild(g, (f) => {
    if (out.has(f)) return [];
    if (isCell(f)) return [f];
    const cells = withCells(show, f).slice(1);
    return cells.some((c) => out.has(c)) ? cells.filter((c) => !out.has(c)) : [f];
  });
}

/** Adds ids at the end. A whole fixture replaces its single cells. */
export function putIn(g: Members, ids: FixtureId[]): Members {
  const inside = new Set(g.fixtures);
  const add = ids.filter((f) => !holds(inside, f));
  const whole = new Set(add.filter((f) => !isCell(f)));
  return rebuild(g, (f) => (isCell(f) && whole.has(mainOf(f)) ? [] : [f]), add);
}

/** A tap: in when it is out, out when it is in. */
export const tapUnit = (show: Show, g: Members, f: FixtureId): Members =>
  (holds(new Set(g.fixtures), f) ? takeOut(show, g, [f]) : putIn(g, [f]));
