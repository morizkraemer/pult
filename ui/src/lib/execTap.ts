// What tapping an executor's display (its label) does: Executor settings >
// Display > Tap. Any of the executor's key functions; Select by default
// (MA3: a label tap always selects). Kept per executor in the show's ui map
// (`exec_tap`, executor id -> key function), like the Display mode. A typed
// command (Edit, Store, Assign, Label …) still takes the tap first.
import type { Executor, KeyFunction, Show } from './types';
import { engine } from './engine.svelte';
import { ui } from './ui.svelte';
import { isMenuPress } from './executorPopup';
import { openCueList } from './cueList.svelte';

export const DEFAULT_TAP: KeyFunction = 'select_executor';
/** Functions that act while held: the display presses on touch and lets go on release. */
const HOLDS: KeyFunction[] = ['flash', 'temp', 'swap'];
/** Holding the display then fires the function, so it does not open the settings (right-click or Setup does). */
export const holdsTap = (show: Show | null | undefined, e: Executor | null) => !!e && HOLDS.includes(tapOf(show, e.id));

export function tapOf(show: Show | null | undefined, id: number | null | undefined): KeyFunction {
  if (id == null) return DEFAULT_TAP;
  const m = show?.ui?.exec_tap as Record<string, KeyFunction> | undefined;
  return m?.[String(id)] ?? DEFAULT_TAP;
}

export function setTapValue(show: Show | null | undefined, id: number, f: KeyFunction): Record<string, KeyFunction> | null {
  const m = { ...((show?.ui?.exec_tap as Record<string, KeyFunction> | undefined) ?? {}) };
  if (f === DEFAULT_TAP) delete m[String(id)]; else m[String(id)] = f;
  return Object.keys(m).length ? m : null;
}

const typing = () => !!ui.line.trim() || !!ui.pick;
let held: { exec: number; func: KeyFunction } | null = null;

/** Wire these to the display's pointerdown / pointerup (+leave, cancel) / click. */
export function displayTap(e: () => Executor | null, words: () => string) {
  const fn = () => { const x = e(); return x && x.assignment !== 'empty' ? tapOf(engine.show, x.id) : DEFAULT_TAP; };
  return {
    down(ev: PointerEvent) {
      const x = e();
      if (isMenuPress(ev) || ev.button !== 0 || !x || typing()) return;
      const f = fn();
      if (!HOLDS.includes(f)) return;
      held = { exec: x.id, func: f };
      engine.fire({ cmd: 'executor_fn', executor: x.id, func: f, pressed: true });
    },
    up() {
      if (!held) return;
      engine.fire({ cmd: 'executor_fn', executor: held.exec, func: held.func, pressed: false });
      held = null;
    },
    click(ev?: MouseEvent) {
      const at = (ev?.currentTarget as Element | null)?.getBoundingClientRect();
      const x = e();
      const f = fn();
      if (x && !typing() && HOLDS.includes(f)) return; // pressed and let go already
      ui.object(words(), () => {
        if (!x) return;
        if (f === 'select_executor') { ui.selectedExecutor = ui.selectedExecutor === x.id ? null : x.id; return; }
        if (f === 'empty') return;
        // Load / Goto: the sequence's cue list (MA3), like the keys.
        if (f === 'load' || f === 'goto') { openCueList(x.id, f === 'goto', at); return; }
        engine.fire({ cmd: 'executor_fn', executor: x.id, func: f, pressed: true });
        engine.fire({ cmd: 'executor_fn', executor: x.id, func: f, pressed: false });
      });
    },
  };
}
