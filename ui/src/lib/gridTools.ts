// MA3 Selection Grid Tool Bar: pure functions on the grid's cells.
// Every tool takes all cells and the picked fixtures (Setup); with nothing
// picked it works on the whole selection.
import type { FixtureId } from './types';

export type Cell3 = [FixtureId, number, number, number];
type Move = (cells: Cell3[]) => Cell3[];

/** Fixture 1.2 before 1.10. */
const byNumber = (a: FixtureId, b: FixtureId) => { const [p, q] = [a, b].map((f) => String(f).split('.').map(Number)); return p[0] - q[0] || (p[1] ?? 0) - (q[1] ?? 0); };
const min = (cs: Cell3[], k: 1 | 2 | 3) => Math.min(...cs.map((c) => c[k]));
const max = (cs: Cell3[], k: 1 | 2 | 3) => Math.max(...cs.map((c) => c[k]));
const line = (cs: Cell3[]): Cell3[] => cs.map(([f], i) => [f, i, 0, 0]);

/** Rows (same Y and Z) of these cells. */
function rows(cs: Cell3[]): Cell3[][] {
  const by = new Map<string, Cell3[]>();
  for (const c of cs) { const k = `${c[2]},${c[3]}`; by.set(k, [...(by.get(k) ?? []), c]); }
  return [...by.values()];
}
/** Shifts each row by `to(row min, row max)` columns. */
const shiftRows = (cs: Cell3[], to: (lo: number, hi: number) => number): Cell3[] =>
  rows(cs).flatMap((r) => { const d = to(min(r, 1), max(r, 1)); return r.map(([f, x, y, z]): Cell3 => [f, x + d, y, z]); });
/** Closes empty columns, rows and layers. */
function gaps(cs: Cell3[]): Cell3[] {
  const rank = ([1, 2, 3] as const).map((k) => { const at = min(cs, k); return new Map([...new Set(cs.map((c) => c[k]))].sort((a, b) => a - b).map((v, i) => [v, at + i])); });
  return cs.map(([f, x, y, z]) => [f, rank[0].get(x)!, rank[1].get(y)!, rank[2].get(z)!]);
}
/** Every row exactly centred; X spacing doubles when a row would land on half a column. */
function symmetrical(cs: Cell3[]): Cell3[] {
  const odd = new Set(rows(cs).map((r) => (max(r, 1) + min(r, 1)) & 1)).size > 1;
  const s = odd ? cs.map(([f, x, y, z]): Cell3 => [f, x * 2, y, z]) : cs;
  const mid = min(s, 1) + max(s, 1);
  return shiftRows(s, (lo, hi) => Math.floor((mid - lo - hi) / 2));
}

export type ToolId = 'byId' | 'rows' | 'cols' | 'gaps' | 'offset' | 'left' | 'centre' | 'right' | 'swap' | 'cw' | 'ccw' | 'mirrorX' | 'mirrorY' | 'spread' | 'squeeze' | 'symmetrical';
export const TOOLS: Record<ToolId, Move> = {
  byId: (cs) => line([...cs].sort((a, b) => byNumber(a[0], b[0]))),
  rows: (cs) => line([...cs].sort((a, b) => a[3] - b[3] || a[2] - b[2] || a[1] - b[1])),
  cols: (cs) => line([...cs].sort((a, b) => a[3] - b[3] || a[1] - b[1] || a[2] - b[2])),
  gaps,
  offset: (cs) => { const [a, b, c] = [min(cs, 1), min(cs, 2), min(cs, 3)]; return cs.map(([f, x, y, z]) => [f, x - a, y - b, z - c]); },
  left: (cs) => { const a = min(cs, 1); return shiftRows(cs, (lo) => a - lo); },
  centre: (cs) => { const m = min(cs, 1) + max(cs, 1); return shiftRows(cs, (lo, hi) => Math.floor((m - lo - hi) / 2)); },
  right: (cs) => { const b = max(cs, 1); return shiftRows(cs, (_, hi) => b - hi); },
  swap: (cs) => cs.map(([f, x, y, z]) => [f, y, x, z]),
  cw: (cs) => { const [a, b, h] = [min(cs, 1), min(cs, 2), max(cs, 2)]; return cs.map(([f, x, y, z]) => [f, a + h - y, b + x - a, z]); },
  ccw: (cs) => { const [a, b, w] = [min(cs, 1), min(cs, 2), max(cs, 1)]; return cs.map(([f, x, y, z]) => [f, a + y - b, b + w - x, z]); },
  mirrorX: (cs) => { const s = min(cs, 1) + max(cs, 1); return cs.map(([f, x, y, z]) => [f, s - x, y, z]); },
  mirrorY: (cs) => { const s = min(cs, 2) + max(cs, 2); return cs.map(([f, x, y, z]) => [f, x, s - y, z]); },
  spread: (cs) => { const a = min(cs, 1); return cs.map(([f, x, y, z]) => [f, a + (x - a) * 2, y, z]); },
  // Boxes with no room between them stay side by side.
  squeeze: (cs) => { const a = min(cs, 1); return rows(cs).flatMap((r) => { let next = a; return [...r].sort((p, q) => p[1] - q[1]).map(([f, x, y, z]): Cell3 => { const to = Math.max(next, a + Math.floor((x - a) / 2)); next = to + 1; return [f, to, y, z]; }); }); },
  symmetrical,
};

/** Puts these cells in place; other fixtures in the way go to the cells that got free (MA3 Setup). */
function put(cells: Cell3[], moved: Cell3[]): Cell3[] {
  const key = (c: Cell3) => `${c[1]},${c[2]},${c[3]}`;
  const to = new Map(moved.map((c) => [c[0], c])), target = new Set(moved.map(key));
  const free = cells.filter((c) => to.has(c[0]) && !target.has(key(c)));
  return cells.map((c) => {
    const at = to.get(c[0]) ?? (target.has(key(c)) ? free.shift() : undefined);
    return at ? [c[0], at[1], at[2], at[3]] : c;
  });
}

/** Runs a tool on the picked cells (all when none are picked). */
export const runTool = (id: ToolId, cells: Cell3[], picked: ReadonlySet<FixtureId>): Cell3[] =>
  put(cells, TOOLS[id](cells.filter((c) => !picked.size || picked.has(c[0]))));

/** Tools that would leave every box where it is now (their keys are greyed out). */
export const idleTools = (cells: Cell3[], picked: ReadonlySet<FixtureId>): Set<ToolId> =>
  new Set((Object.keys(TOOLS) as ToolId[]).filter((id) => {
    const to = new Map(runTool(id, cells, picked).map((c) => [c[0], c]));
    return cells.every(([f, x, y, z]) => { const c = to.get(f)!; return c[1] === x && c[2] === y && c[3] === z; });
  }));

/** Moves the picked cells together. */
export const moveCells = (cells: Cell3[], picked: ReadonlySet<FixtureId>, dx: number, dy: number, dz = 0): Cell3[] =>
  put(cells, cells.filter((c) => picked.has(c[0])).map(([f, x, y, z]) => [f, x + dx, y + dy, z + dz]));
