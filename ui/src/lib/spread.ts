// Spread (Pult): executors stacked directly on top of each other in one
// column of a surface that hold the same sequence, the same speed master
// or the rate master. The Playbacks window draws them as one tile and
// Executor settings shows them as one strip.
import { surfaceGrid, surfaceOf, type SurfaceGrid } from './controllers';
import type { Assignment, Executor, KeyFunction, Show } from './types';

export type SpreadMember = SurfaceGrid['execs'][number] & { exec: Executor };

/** What can be spread: `id` is the same for every executor of one spread,
 *  `hue` picks its frame colour, `keys` are the key functions new members
 *  get in turn (then `fallback`). */
export interface SpreadKind { id: string; hue: number; keys: KeyFunction[]; fallback: KeyFunction }
export function spreadKind(a: Assignment | null | undefined): SpreadKind | null {
  if (!a || a === 'empty') return null;
  if (a === 'rate_master') return { id: 'rate', hue: 1, keys: ['half_speed', 'double_speed', 'rate1'], fallback: 'select_executor' };
  if (typeof a !== 'object') return null;
  if ('sequence' in a) return { id: `seq${a.sequence}`, hue: a.sequence, keys: ['go', 'go_back', 'flash', 'pause', 'top', 'off'], fallback: 'toggle' };
  // A speed master's first executor has Learn; the next ones Half, Double, Speed1.
  if ('speed_master' in a) return { id: `sm${a.speed_master}`, hue: a.speed_master + 3, keys: ['learn', 'half_speed', 'double_speed', 'speed1'], fallback: 'select_executor' };
  return null;
}
const kindOf = (e: Executor | undefined) => spreadKind(e?.assignment)?.id ?? null;

/** The spread an executor is in, top first (one entry when it stands alone; empty when on no surface). */
export function spreadRun(show: Show | null | undefined, e: Executor | null | undefined): SpreadMember[] {
  if (!show || !e) return [];
  const on = surfaceOf(show, e.slot);
  if (!on) return [];
  const g = surfaceGrid(on.surface);
  const at = (slot: number) => show.executors.find((x) => x.page === e.page && x.slot === slot);
  const me = g.execs.find((x) => x.slot === e.slot);
  if (!me) return [];
  const seq = kindOf(e);
  if (seq == null || me.cols !== 1) return [{ ...me, exec: e }];
  const col = g.execs.filter((x) => x.col === me.col && x.cols === 1).sort((a, b) => a.row - b.row);
  let lo = col.indexOf(me), hi = lo;
  while (lo > 0 && col[lo - 1].row + col[lo - 1].rows === col[lo].row && kindOf(at(col[lo - 1].slot)) === seq) lo--;
  while (hi < col.length - 1 && col[hi].row + col[hi].rows === col[hi + 1].row && kindOf(at(col[hi + 1].slot)) === seq) hi++;
  return col.slice(lo, hi + 1).map((x) => ({ ...x, exec: at(x.slot)! }));
}

/** The executor whose display a spread shows: its first fader, else its top executor. */
export function spreadOwner<T extends { kind: string; slot: number }>(run: T[]): T | undefined {
  return run.find((m) => m.kind === 'fader') ?? run[0];
}
