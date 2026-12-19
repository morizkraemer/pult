// Executor settings as a pop-up. MA3: tap the label in Assign mode, or Edit +
// tap the executor; on onPC a right-click is Edit. Pult: holding an executor
// turns on Setup mode (tap edits). Keys stay momentary: holding one never opens anything, and a
// right-click on a key or fader opens the settings without firing it.
import { ui } from './ui.svelte';
import { screens } from './screen.svelte';

export function openExecutor(id: number) {
  ui.selectedExecutor = id;
  screens.popup = { kind: 'executor' };
}

/** The kind of the last pointer that went down anywhere (mouse, touch, pen). */
let lastPointer = 'mouse';
if (typeof window !== 'undefined') {
  window.addEventListener('pointerdown', (e) => { lastPointer = e.pointerType; }, true);
}

/** A pointer-down that is really a right-click (or a macOS Ctrl-click):
 * it must not press an executor key or move a fader. */
export const isMenuPress = (e: PointerEvent) => e.button !== 0 || (e.ctrlKey && e.pointerType === 'mouse');

/** contextmenu handler for executor keys and faders: a mouse right-click
 * opens the executor's settings. A touch long-press (which some browsers
 * also report as contextmenu) does nothing, so a held Flash stays a flash. */
export function executorMenu(ev: MouseEvent, id: number | null | undefined) {
  ev.preventDefault();
  if (id == null || lastPointer !== 'mouse') return;
  openExecutor(id);
}

/** Holding an executor (or an empty slot) turns on Setup mode: then a tap
 *  edits, a drag moves. Done on the floating bar, or Esc, leaves it. */
export function holdSetup() { ui.execSetup = true; }
