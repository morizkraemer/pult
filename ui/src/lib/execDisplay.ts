// What an executor's label shows (Executor settings > This executor >
// Display). Kept per executor in the show's ui map (`exec_display`,
// executor id -> mode), like other screen-only looks.
//   name:  number, name, current → next cue (default)
//   cues:  number and name, then the cue stack: the current cue
//          highlighted and the cues after it, as many as fit.
import type { Show } from './types';
import type { ExecView } from './executors';

export type ExecDisplay = 'name' | 'cues';
export const EXEC_DISPLAYS: { id: ExecDisplay; label: string; hint: string }[] = [
  { id: 'name', label: 'Name', hint: 'name and current → next cue' },
  { id: 'cues', label: 'Cue stack', hint: 'the current cue and the cues after it' },
];

export function displayOf(show: Show | null | undefined, id: number | null | undefined): ExecDisplay {
  if (id == null) return 'name';
  const m = show?.ui?.exec_display as Record<string, ExecDisplay> | undefined;
  return m?.[String(id)] === 'cues' ? 'cues' : 'name';
}

export function setDisplayValue(show: Show | null | undefined, id: number, d: ExecDisplay): Record<string, ExecDisplay> | null {
  const m = { ...((show?.ui?.exec_display as Record<string, ExecDisplay> | undefined) ?? {}) };
  if (d === 'name') delete m[String(id)]; else m[String(id)] = d;
  return Object.keys(m).length ? m : null;
}

export interface StackRow { number: number; name: string; cur: boolean }

/** The cue stack from the current cue on (or from the first cue when off), at most `n` rows. */
export function cueStack(show: Show | null | undefined, x: ExecView, n = 12): StackRow[] {
  const seq = x.sequence != null ? show?.sequences.find((s) => s.id === x.sequence) : undefined;
  if (!seq) return [];
  const at = x.playback ? Math.max(0, seq.cues.findIndex((c) => c.number === x.playback!.cue_number)) : 0;
  return seq.cues.slice(at, at + n).map((c, i) => ({ number: c.number, name: c.name, cur: !!x.playback && i === 0 }));
}

export const cueNum = (n: number) => (Number.isInteger(n) ? String(n) : n.toFixed(3).replace(/0+$/, ''));
