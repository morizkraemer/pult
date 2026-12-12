// Folding sub-fixtures (cells) in fixture lists, MA3 style: a fixture with
// cells shows an arrow left of its name; its cells (301.1 …) are listed under
// it only while it is unfolded. Folded is the default (MA3), so a show with
// four 16-cell bars has four rows, not 68.
//
// Which fixtures are unfolded is kept per window as text in the window's
// settings (`open`): "all", or fixture numbers "301,302". Pure functions,
// tested in fold.test.ts.

export type Open = 'all' | Set<number>;

/** Reads the window setting. Anything else than "all" is a number list. */
export function readOpen(v: unknown): Open {
  if (v === 'all') return 'all';
  if (typeof v === 'number') return new Set([v]);
  if (typeof v !== 'string' || !v) return new Set();
  return new Set(v.split(',').map((x) => parseInt(x)).filter((n) => Number.isFinite(n)));
}

/** Back to the setting's text. */
export function writeOpen(o: Open): string {
  return o === 'all' ? 'all' : [...o].sort((a, b) => a - b).join(',');
}

export const isOpen = (o: Open, fixture: number) => o === 'all' || o.has(fixture);

/** Flips one fixture. `withCells` = every fixture that has cells (to undo "all"). */
export function toggle(o: Open, fixture: number, withCells: number[]): Open {
  const s = o === 'all' ? new Set(withCells) : new Set(o);
  if (s.has(fixture)) s.delete(fixture); else s.add(fixture);
  return withCells.length > 0 && withCells.every((f) => s.has(f)) ? 'all' : s;
}

/** One line for a folded fixture's column that only its cells have:
 * the value when every cell has the same, else lowest–highest. */
export function summary(values: (number | undefined)[], text: (v: number) => string): string {
  const vs = values.filter((v): v is number => v !== undefined);
  if (!vs.length) return '';
  const lo = Math.min(...vs), hi = Math.max(...vs);
  const a = text(lo), b = text(hi);
  return a === b ? a : `${a}–${b}`;
}
