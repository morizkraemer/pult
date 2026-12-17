// What every executor display says, the same in every style (fader column,
// Labels / display-only tiles, knob tiles and dials, keys): the name and the
// level on top, below it what the executor is doing in words that fit its
// type. The executor number is left out: it shows while a command is typed
// (that is when you need it, to tap or type it).
//
//   sequence, running   2  Odd lamps            › 3
//   sequence, fading    2  Odd lamps  (row fills with the fade)
//   sequence, off       off            (or: 5 loaded)
//   group master        group master
//   speed master        120 bpm        (no level: the bpm is the value)
//   rate master         ×1.00
//   grand master        (one row; Blackout when on)
import type { Show, Snapshot } from './types';
import { bpmSources } from './bpmSource.svelte';
import { speedMasterOf, speedMasterText, type ExecView } from './executors';
import { cueNum } from './execDisplay';

export interface LabelLine {
  /** Cue number (sequences). */
  num?: string;
  text: string;
  /** Next cue number, "› 3". */
  next?: string;
  nextName?: string;
  /** 0-1 while a fade runs (fader-driven or timed). */
  progress?: number;
  tone?: 'dim' | 'load' | 'warn' | 'value';
}

export interface ExecLabel {
  name: string;
  /** Fader function when not Master (XF, TMP, RATE, SPD). */
  fn: string;
  /** Level 0-100 as text, '' when the line already is the value. */
  level: string;
  /** Master at full: drawn quiet, nothing to look at. */
  full: boolean;
  line: LabelLine | null;
}

const FN: Record<string, string> = { crossfade: 'XF', rate: 'RATE', speed: 'SPD', temp: 'TMP' };

export function execLabel(show: Show | null | undefined, snap: Snapshot | null | undefined, x: ExecView): ExecLabel {
  const e = x.exec;
  const none: ExecLabel = { name: x.name, fn: '', level: '', full: true, line: null };
  if (!e || e.assignment === 'empty') return none;
  const a = e.assignment;
  const fn = FN[e.fader] ?? '';
  const pct = Math.round(x.level * 100);
  const base = { name: x.name, fn, level: String(pct), full: !fn && pct >= 100 };
  const sm = speedMasterOf(a);
  if (sm != null) return { ...base, fn: '', level: '', full: true, line: { text: speedMasterText(snap, sm) + (bpmSources.of(sm) === 'link' ? ' · Link' : ''), tone: 'value' } };
  if (a === 'rate_master') return { ...base, fn: '', level: '', full: true, line: { text: `×${(x.level * 2).toFixed(2)}`, tone: 'value' } };
  if (a === 'grand_master') return { ...base, fn: '', line: snap?.state.blackout ? { text: 'Blackout', tone: 'warn' } : null };
  if (typeof a === 'object' && 'group_master' in a) {
    const g = show?.groups.find((g) => g.id === a.group_master);
    return { ...base, name: g?.name ?? `Group ${a.group_master}`, line: { text: 'group master', tone: 'dim' } };
  }
  if (!x.isSequence) return { ...base, line: null };
  const pb = x.playback;
  if (!pb) {
    const ld = x.sequence != null ? snap?.state.loaded?.[String(x.sequence)] : undefined;
    return { ...base, line: ld != null ? { num: cueNum(ld), text: 'loaded', tone: 'load' } : { text: 'off', tone: 'dim' } };
  }
  if (pb.releasing) return { ...base, line: { text: 'going off', tone: 'dim' } };
  const seq = show?.sequences.find((s) => s.id === x.sequence);
  const one = (seq?.cues.length ?? 0) <= 1;
  const next = pb.next_cue_number != null && pb.next_cue_number !== pb.cue_number && !one ? cueNum(pb.next_cue_number) : undefined;
  return {
    ...base,
    line: {
      // A one-cue sequence (a bump, a chase in one cue): no number or next, just its cue name (or on).
      ...(one ? {} : { num: cueNum(pb.cue_number) }),
      text: one ? pb.cue_name || 'on' : pb.cue_name || `Cue ${cueNum(pb.cue_number)}`,
      next, nextName: next ? pb.next_cue_name ?? undefined : undefined,
      ...(pb.crossfade != null ? { progress: pb.crossfade } : {}),
      ...(pb.paused ? { tone: 'warn' as const, text: `${pb.cue_name || `Cue ${cueNum(pb.cue_number)}`} · paused` } : {}),
    },
  };
}
