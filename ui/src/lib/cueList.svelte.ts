// MA3 Load / Goto executor key functions: the key opens a list of the
// sequence's cues; a pick loads that cue (the next Go / Flash / Temp starts
// there) or, for Goto, plays it at once. Select is the third key function the
// screen handles itself. Touch keys call `screenKey`; controller keys arrive
// as a `cue_list` screen event (lib/controller.svelte.ts).
import { engine } from './engine.svelte';
import { cursor } from './cursor.svelte';
import { ui } from './ui.svelte';
import { cueNum } from './execDisplay';
import type { Executor, KeyFunction } from './types';

class CueList {
  open = $state<{ sequence: number | null; goto: boolean; at: DOMRect } | null>(null);
}
export const cueList = new CueList();

/** Where a controller key's list opens: the middle of the screen. */
export function screenMiddle(): DOMRect {
  const w = typeof window === 'undefined' ? 1024 : window.innerWidth;
  const h = typeof window === 'undefined' ? 768 : window.innerHeight;
  return new DOMRect(w / 2 - 120, h / 3, 240, 0);
}

export function openCueList(executor: number, goto: boolean, at: DOMRect = screenMiddle()) {
  // The executor's own knob scrolls the list and its key picks (lib/cursor).
  cursor.openedBy(executor);
  cueList.open = { sequence: seqOfExec(engine.show?.executors.find((x) => x.id === executor)), goto, at };
}

/** The same list for a sequence itself (Pool action Load / Goto in a Sequences pool). */
export function openSequenceCues(sequence: number, goto: boolean, at: DOMRect = screenMiddle()) {
  cursor.openedBy(null);
  cueList.open = { sequence, goto, at };
}

/** Key functions the screen does itself (no executor_key to the engine). */
export const SCREEN_KEYS: KeyFunction[] = ['select_executor', 'load', 'goto'];

/** A touch press on a key with a screen-side function: does it and returns
 *  true; else false (the caller sends executor_key). */
export function screenKey(e: Executor, k: KeyFunction | undefined, at: DOMRect): boolean {
  if (k === 'select_executor') { ui.selectedExecutor = e.id; return true; }
  if (k === 'load' || k === 'goto') { openCueList(e.id, k === 'goto', at); return true; }
  return false;
}

export const seqOfExec = (e: Executor | undefined | null): number | null =>
  e && typeof e.assignment === 'object' && 'sequence' in e.assignment ? e.assignment.sequence : null;

/** Loads (MA3 Load) or plays (Goto) cue `number` of sequence `seq`. */
export function pickCue(seq: number, number: number, goto: boolean) {
  const s = engine.show?.sequences.find((q) => q.id === seq);
  const i = s?.cues.findIndex((c) => c.number === number) ?? -1;
  if (!s || i < 0) { ui.echo = { text: `Sequence ${seq} has no cue ${cueNum(number)}`, error: true }; return; }
  const text = `${goto ? 'Goto' : 'Load'} Sequence ${seq} Cue ${cueNum(number)}`;
  ui.echo = { text, error: false };
  engine.send(goto ? { cmd: 'goto', sequence: seq, cue: i } : ({ cmd: 'load', sequence: seq, number } as never))
    .catch((err: Error) => { ui.echo = { text: `${text} failed: ${err.message}`, error: true }; });
}
