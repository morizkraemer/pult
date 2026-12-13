// What the slim labels show per strip (Playbacks "Labels only", short
// Playbacks windows, the playback bar): the strip executor, its knobs
// (second functions or own executors) and the executors of its pads.
import { engine } from './engine.svelte';
import { execView, type ExecView } from './executors';
import { KNOB_FNS, type PlaybackModel } from './controllers';
import type { Show, Snapshot } from './types';

export type KnobLabel = { fn: string; value: number; text: (v: number) => string; set: (v: number) => void };
export type StripLabel = { x: ExecView; knobs: KnobLabel[]; keys: number; pads: ExecView[] };

const seqOf = (x: ExecView) => (x.exec && typeof x.exec.assignment === 'object' && 'sequence' in x.exec.assignment ? x.exec.assignment.sequence : null);
const times = (v: number) => `x${(v * 2).toFixed(2)}`;
const pct = (v: number) => `${Math.round(v * 100)}%`;

/** A knob as a second function of the strip executor: Speed / Rate of its sequence, or its master. */
export function knobFn(snap: Snapshot | null | undefined, page: number, x: ExecView, func: 'speed' | 'rate' | 'master'): KnobLabel {
  const fn = KNOB_FNS.find((f) => f.id === func)!.short;
  if (func === 'master') return { fn, value: x.level, text: pct, set: (v) => engine.fire({ cmd: 'fader', page, slot: x.slot, value: v }) };
  const seq = seqOf(x);
  const value = seq == null ? 0.5 : (func === 'speed' ? snap?.state.seq_speed : snap?.state.seq_rate)?.[String(seq)] ?? 0.5;
  return { fn, value, text: times, set: (v) => engine.fire({ cmd: 'exec_knob', page, slot: x.slot, func, value: v }) };
}

export function stripLabels(show: Show, snap: Snapshot | null | undefined, page: number, model: PlaybackModel | null, execs: ExecView[]): StripLabel[] {
  const view = (slot: number) => execView(show, snap ?? null, page, slot);
  return execs.map((x) => {
    const c = model?.cols.find((k) => k.slot === x.slot);
    const cells = [...(c?.above ?? []), ...(c?.below ?? [])];
    const knobs = cells.flatMap((k): KnobLabel[] => {
      if (k.kind === 'fn') return [knobFn(snap, page, x, k.func)];
      if (k.kind === 'own-knob') { const v = view(k.slot); return [{ fn: v.name || `${page}.${k.slot}`, value: v.level, text: pct, set: () => {} }]; }
      return [];
    });
    const pads = cells.flatMap((k) => (k.kind === 'own-key' ? [view(k.slot)] : []));
    return { x, knobs, keys: c ? c.keys : 3, pads };
  });
}
