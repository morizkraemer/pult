// MA3 Default Pool Action, a setting of every pool window: what a tap on a
// stored tile does while the command line is empty. Per window, so one
// Sequences pool can select and the one next to it can flash. A typed command
// (Store, Delete, Label …) still takes the tile, whatever is set here.
import type { WindowType } from './layout';
import type { KeyFunction } from './types';
import { engine } from './engine.svelte';
import { openSequenceCues } from './cueList.svelte';

export type PoolAction = 'select' | 'call' | 'at' | 'selfix' | 'toggle' | 'go' | 'flash' | 'temp' | 'off' | 'goto' | 'load' | 'none';

const LABEL: Record<PoolAction, string> = { select: 'Select', call: 'Call', at: 'At', selfix: 'SelFix / At', toggle: 'Toggle', go: 'Go+',
  flash: 'Flash', temp: 'Temp', off: 'Off', goto: 'Goto', load: 'Load', none: 'None' };
/** On the title block while the pool does something else than usual. */
export const ACTION_MARK: Record<PoolAction, string> = { ...LABEL, selfix: 'SelFix' };

/** What a tap can do in a pool, its default first. */
const ACTIONS: Partial<Record<WindowType, PoolAction[]>> = {
  groups: ['select', 'toggle', 'none'],
  presets: ['at', 'selfix', 'none'],
  phasers: ['at', 'selfix', 'none'],
  sequences: ['select', 'go', 'toggle', 'flash', 'temp', 'off', 'goto', 'load', 'none'],
  layouts: ['select', 'none'],
  appearances: ['call', 'none'],
  views: ['call', 'none'], macros: ['call', 'none'], pages: ['call', 'none'], shapes: ['call', 'none'], 'matricks-pool': ['call', 'none'],
};
export const poolActions = (t: WindowType): PoolAction[] => ACTIONS[t] ?? [];
export const actionLabel = (t: WindowType, a: PoolAction) => (t === 'appearances' && a === 'call' ? 'Edit' : LABEL[a]);

/** The window's Pool action when it isn't the pool's default (or isn't one this pool has). */
export function changedAction(t: WindowType, set: unknown): PoolAction | undefined {
  const a = poolActions(t);
  return a.indexOf(set as PoolAction) > 0 ? (set as PoolAction) : undefined;
}

/** Acts while the tile is held. */
export const isHeld = (a: PoolAction) => a === 'flash' || a === 'temp';

/** Runs `fn(true)` now and `fn(false)` when this finger lets go, also when the tile is gone by then (another view). */
export function press(e: PointerEvent, fn: (on: boolean) => void) {
  const end = (ev: Event) => {
    // Another finger, or the blur of a field (only the window losing focus counts).
    if (ev instanceof PointerEvent ? ev.pointerId !== e.pointerId : ev.target !== window) return;
    for (const n of ['pointerup', 'pointercancel', 'blur']) window.removeEventListener(n, end, true);
    fn(false);
  };
  for (const n of ['pointerup', 'pointercancel', 'blur']) window.addEventListener(n, end, true);
  fn(true);
}

/** A Pool action on a sequence, whether it sits on an executor or not. */
export function sequenceAction(sequence: number, a: PoolAction, at: DOMRect, pressed: boolean) {
  if (a === 'goto' || a === 'load') { openSequenceCues(sequence, a === 'goto', at); return; }
  engine.fire({ cmd: 'sequence_fn', sequence, func: a as KeyFunction, pressed });
}
