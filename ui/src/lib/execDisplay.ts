// What an executor's label shows (Executor settings > This executor >
// Display). Kept per executor in the show's ui map (`exec_display`,
// executor id -> mode), like other screen-only looks.
//   name:  number, name, current → next cue (default)
//   cues:  number and name, then the cue stack: the current cue
//          highlighted and the cues after it, as many as fit.
//   next:  current cue, next cue and its fade / delay.
//   value: the name and the level, big (a big knob on knobs).
import type { Show } from './types';
import type { ExecView } from './executors';

export type ExecDisplay = 'name' | 'cues' | 'next' | 'value' | 'none';
export const EXEC_DISPLAYS: { id: ExecDisplay; label: string; hint: string; seq?: boolean; spread?: boolean }[] = [
  { id: 'name', label: 'Name', hint: 'name and current → next cue' },
  { id: 'cues', label: 'Cue stack', hint: 'the current cue and the cues after it', seq: true },
  { id: 'next', label: 'Next cue', hint: 'current cue, next cue and its timing', seq: true },
  { id: 'value', label: 'Value', hint: 'the name and the level, big' },
  // Spread only: a knob / fader of a spread without its own display (the default there, except on the spread's display executor).
  { id: 'none', label: 'None', hint: 'no display, just the control (the spread shows one)', spread: true },
];

/** dflt: what an unset executor shows ('none' for the extra knobs / faders of a spread). */
export function displayOf(show: Show | null | undefined, id: number | null | undefined, dflt: ExecDisplay = 'name'): ExecDisplay {
  if (id == null) return dflt;
  const m = show?.ui?.exec_display as Record<string, ExecDisplay> | undefined;
  const raw = m?.[String(id)] as string | undefined;
  const v = (raw === 'big' ? 'value' : raw) as ExecDisplay | undefined; // 'big' (Big name) merged into Value
  return EXEC_DISPLAYS.some((d) => d.id === v) ? v! : dflt;
}

export function setDisplayValue(show: Show | null | undefined, id: number, d: ExecDisplay, dflt: ExecDisplay = 'name'): Record<string, ExecDisplay> | null {
  const m = { ...((show?.ui?.exec_display as Record<string, ExecDisplay> | undefined) ?? {}) };
  if (d === dflt) delete m[String(id)]; else m[String(id)] = d;
  return Object.keys(m).length ? m : null;
}

export interface StackRow {
  number: number; name: string; cur: boolean;
  /** The cue a fader-driven fade (X-Fade, Temp) comes from, shown above the current one. */
  from?: boolean;
  /** How far a fader-driven fade into this (current) cue has run, 0-1. */
  progress?: number;
}

/** The cue stack from the current cue on (or from the first cue when off),
 *  at most `n` rows; wrapping sequences go round to their first cues. While
 *  a fader drives the fade, the cue it comes from sits above the current one. */
export function cueStack(show: Show | null | undefined, x: ExecView, n = 12): StackRow[] {
  const seq = x.sequence != null ? show?.sequences.find((s) => s.id === x.sequence) : undefined;
  if (!seq) return [];
  const pb = x.playback;
  const at = pb ? Math.max(0, seq.cues.findIndex((c) => c.number === pb.cue_number)) : 0;
  const order = seq.wrap ? [...seq.cues.slice(at), ...seq.cues.slice(0, at)] : seq.cues.slice(at);
  const fading = pb?.crossfade != null;
  const rows: StackRow[] = order.slice(0, n).map((c, i) => ({
    number: c.number, name: c.name, cur: !!pb && i === 0,
    ...(i === 0 && fading ? { progress: pb!.crossfade! } : {}),
  }));
  const from = fading && pb!.from_cue_number != null ? seq.cues.find((c) => c.number === pb!.from_cue_number) : undefined;
  if (from && from.number !== pb!.cue_number) {
    const rest = rows.filter((r) => r.number !== from.number);
    return [{ number: from.number, name: from.name, cur: false, from: true }, ...rest].slice(0, n);
  }
  return rows;
}

/** The mode an executor's label uses: sequence-only modes fall back to the name on masters. */
export function modeFor(show: Show | null | undefined, x: ExecView): ExecDisplay {
  if (!x.exec || x.exec.assignment === 'empty') return 'name';
  const d = displayOf(show, x.exec.id);
  if (d === 'none') return 'name';
  return EXEC_DISPLAYS.find((m) => m.id === d)?.seq && !x.isSequence ? 'name' : d;
}

/** Current and next cue with the next cue's timing (Display: Next cue). */
export function nextInfo(show: Show | null | undefined, x: ExecView) {
  const seq = x.sequence != null ? show?.sequences.find((s) => s.id === x.sequence) : undefined;
  if (!seq) return null;
  const pb = x.playback;
  const i = pb ? seq.cues.findIndex((c) => c.number === pb.cue_number) : -1;
  const cur = i >= 0 ? seq.cues[i] : null;
  const next = pb ? (pb.next_cue_number != null ? seq.cues.find((c) => c.number === pb.next_cue_number) ?? null : null) : seq.cues[0] ?? null;
  return { cur, next };
}

export const secs = (t: number) => `${Math.round(t * 10) / 10}s`;
/** A cue number for display: at most 3 decimals like MA3, float noise
 *  dropped (2.0999999046325684 shows as 2.1). */
export const cueNum = (n: number | null | undefined) => (n == null || !Number.isFinite(n) ? '' : String(Math.round(n * 1000) / 1000));
