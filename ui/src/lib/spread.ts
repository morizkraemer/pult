// Spread (Pult): executors stacked directly on top of each other in one
// column of a surface that hold the same sequence. The Playbacks window
// draws them as one tile and Executor settings shows them as one strip.
import { surfaceGrid, surfaceOf, type SurfaceGrid } from './controllers';
import type { Executor, Show } from './types';

export type SpreadMember = SurfaceGrid['execs'][number] & { exec: Executor };

const seqOf = (e: Executor | undefined) => e && typeof e.assignment === 'object' && 'sequence' in e.assignment ? e.assignment.sequence : null;

/** The spread an executor is in, top first (one entry when it stands alone; empty when on no surface). */
export function spreadRun(show: Show | null | undefined, e: Executor | null | undefined): SpreadMember[] {
  if (!show || !e) return [];
  const on = surfaceOf(show, e.slot);
  if (!on) return [];
  const g = surfaceGrid(on.surface);
  const at = (slot: number) => show.executors.find((x) => x.page === e.page && x.slot === slot);
  const me = g.execs.find((x) => x.slot === e.slot);
  if (!me) return [];
  const seq = seqOf(e);
  if (seq == null || me.cols !== 1) return [{ ...me, exec: e }];
  const col = g.execs.filter((x) => x.col === me.col && x.cols === 1).sort((a, b) => a.row - b.row);
  let lo = col.indexOf(me), hi = lo;
  while (lo > 0 && col[lo - 1].row + col[lo - 1].rows === col[lo].row && seqOf(at(col[lo - 1].slot)) === seq) lo--;
  while (hi < col.length - 1 && col[hi].row + col[hi].rows === col[hi + 1].row && seqOf(at(col[hi + 1].slot)) === seq) hi++;
  return col.slice(lo, hi + 1).map((x) => ({ ...x, exec: at(x.slot)! }));
}

/** The executor whose display a spread shows: its first fader, else its top executor. */
export function spreadOwner<T extends { kind: string; slot: number }>(run: T[]): T | undefined {
  return run.find((m) => m.kind === 'fader') ?? run[0];
}
