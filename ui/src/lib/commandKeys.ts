// The command keys: on screen (CommandKeys) and from controllers bound to
// a surface's extras. One list so both do the same thing.
// Prev / Next / All step through the selection; Clear is MA3's three steps.

import { cursor } from './cursor.svelte';
import { engine } from './engine.svelte';
import { ui } from './ui.svelte';
import { calc } from './calc.svelte';
import { focus } from './focus.svelte';
import { storePrefs } from './storePrefs.svelte';
import { keysPopup } from './keysPopup.svelte';
import { popups } from './popups.svelte';
import { shortcuts } from './shortcuts.svelte';

export type Mode = 'blind' | 'preview' | 'highlight' | 'freeze';
/** `mode`: a programmer mode the key lights up for while it is on.
 *  `hold`: what holding the key about a second does (after `act` ran on the press). */
export type CommandKey = { l: string; kind?: 'obj' | 'num' | 'go'; mode?: Mode; act: () => void; hold?: () => void };

/** How long a key is held before its `hold` runs (MA3: about a second). */
export const HOLD_MS = 800;

const w = (word: string) => () => ui.type(word);
/** A function key: one function keyword at a time (MA3 / dot2). */
const f = (word: string) => () => ui.fn(word);
const fire = (cmd: string) => () => engine.fire({ cmd });

/** What the next Clear does (MA3: selection, then active values, then all). */
export function clearStep(): 'selection' | 'active' | 'all' | null {
  const p = engine.snap?.state?.programmer;
  if (!p) return null;
  if (p.selection.length) return 'selection';
  if (p.lines.length || Object.keys(p.values).length) return 'active';
  if (p.inactive_lines?.length || Object.keys(p.inactive_values ?? {}).length) return 'all';
  return null;
}

/** Clear with MA3's feedback, so the middle step (values still on stage, now
 * inactive) does not look like Clear did nothing. */
const CLEAR_ECHO = {
  selection: 'ClearSelection: selection cleared. Values stay on stage.',
  active: 'ClearActive: values inactive but still on stage (phasers keep running). Clear again to clear all.',
  all: 'ClearAll: programmer empty.',
} as const;
function clear() {
  const step = clearStep();
  engine.fire({ cmd: 'clear' });
  if (step) ui.echo = { text: CLEAR_ECHO[step], error: false };
}

export const COMMAND_KEYS: CommandKey[] = [
  { l: 'Fixture', kind: 'obj', act: w('Fixture') }, { l: 'Group', kind: 'obj', act: w('Group') }, { l: 'Preset', kind: 'obj', act: w('Preset') },
  { l: 'Macro', kind: 'obj', act: w('Macro') }, { l: 'Sequ', kind: 'obj', act: w('Sequence') },
  { l: 'Cue', kind: 'obj', act: w('Cue') }, { l: 'Exec', kind: 'obj', act: w('Executor') }, { l: 'Page', kind: 'obj', act: w('Page') },
  // Hold Store: the Store settings pop-up (MA3), and the typed Store goes again.
  { l: 'Store', act: f('Store'), hold: () => { ui.line = ui.line.replace(/\s*Store\s*$/i, ''); storePrefs.open = true; } }, { l: 'Update', act: f('Update') },
  { l: 'Delete', act: f('Delete') }, { l: 'Label', act: f('Label') }, { l: 'Assign', act: f('Assign') }, { l: 'Goto', act: f('Goto') },
  // MA3 Stomp: phasers on the selection stop and hold their static value.
  // (Esc made way: Clear already empties a typed line first, as on MA3.)
  { l: 'Stomp', act: () => (ui.line.trim() ? ui.fn('Stomp') : ui.run('Stomp')) },
  // Cue editing and the programmer modes; Time with a number typed sets programmer time.
  { l: 'Edit', act: f('Edit') }, { l: 'Copy', act: f('Copy') }, { l: 'Move', act: f('Move') },
  { l: 'Time', act: () => (/^[\d.]+$/.test(ui.line.trim()) ? ui.run(`ProgTime ${ui.line.trim()}`) : ui.fn('ProgTime')) },
  { l: 'Blind', mode: 'blind', act: () => ui.run('Blind') },
  { l: 'Prvw', mode: 'preview', act: () => (engine.snap?.state.preview ? ui.run('Preview') : ui.fn('Preview')) },
  { l: 'Highlt', mode: 'highlight', act: () => ui.run('Highlight') }, { l: 'Freeze', mode: 'freeze', act: () => ui.run('Freeze') },
  { l: '/Remove', act: w('/remove') }, { l: '/CueOnly', act: w('/cueonly') },
  // Programming depth: Release, Invert, Align (cycles), If, Attribute, timing,
  // Block / Unblock and /Filter (store only the current feature group).
  { l: 'Release', act: () => (ui.line.trim() ? ui.fn('Release') : ui.run('Release')) },
  { l: 'Invert', act: () => (ui.line.trim() ? ui.fn('Invert') : ui.run('Invert')) },
  { l: 'Align', act: () => (ui.line.trim() ? ui.fn('Align') : ui.run('Align')) },
  { l: 'If', act: w('If') }, { l: 'Attr', act: w('Attribute') },
  { l: 'Fade', act: w('Fade') }, { l: 'Delay', act: w('Delay') }, { l: 'Block', act: f('Block') }, { l: 'Unblock', act: f('Unblock') },
  { l: '/Filter', act: () => ui.type(`/${ui.featureGroup.kind}`) },
  // MA3 Select (Select Executor 1.5, Select Sequence 3), and Up / Down:
  // one level out of / into the fixture structure (sub-fixtures, the
  // selection grid's cells), at once, leaving a typed line as it is.
  { l: 'Select', act: w('Select') },
  { l: 'Up', act: () => ui.run('Up') },
  { l: 'Down', act: () => ui.run('Down') },
  { l: '7', kind: 'num', act: w('7') }, { l: '8', kind: 'num', act: w('8') }, { l: '9', kind: 'num', act: w('9') }, { l: '+', act: w('+') }, { l: 'Thru', act: w('Thru') },
  { l: '4', kind: 'num', act: w('4') }, { l: '5', kind: 'num', act: w('5') }, { l: '6', kind: 'num', act: w('6') }, { l: '-', act: w('-') }, { l: 'At', act: w('At') },
  { l: '1', kind: 'num', act: w('1') }, { l: '2', kind: 'num', act: w('2') }, { l: '3', kind: 'num', act: w('3') }, { l: '.', kind: 'num', act: w('.') }, { l: 'Full', act: () => { ui.type('Full'); ui.run(); } },
  { l: '0', kind: 'num', act: w('0') }, { l: 'Prev', act: fire('select_prev') }, { l: 'Next', act: fire('select_next') }, { l: 'All', act: fire('select_all') },
  { l: 'Oops', act: () => (ui.line.trim() ? ui.backspace() : ui.run('Oops')) },
  { l: 'Go-', act: f('Go-') }, { l: 'Off', act: f('Off') }, { l: 'Pause', act: f('Pause') }, { l: 'Go+', act: f('Go+') },
  // Clear goes one step at a time: a question or list in the way, the typed
  // command line (MA3), any other pop-up, then the programmer (MA3).
  { l: 'Clear', act: () => {
    if (popups.modal) popups.closeTop();
    else if (ui.line.trim()) ui.line = '';
    else if (!popups.closeTop()) clear();
  } },
  { l: 'Please', kind: 'go', act: () => (calc.req && !ui.line.trim() ? calc.please?.() : ui.run()) },
];

/** Keys only a controller has (the screen has its own buttons for these). */
export const CONTROLLER_KEYS: CommandKey[] = [
  // MA3 Help key: the manual's search (Help + typed word searches for it).
  { l: 'Help', act: () => { const t = ui.line.trim(); ui.line = ''; ui.run(t ? `Help ${t}` : 'Help'); } },
  { l: 'Feature +', act: () => ui.stepFeatureGroup(1) },
  { l: 'Feature -', act: () => ui.stepFeatureGroup(-1) },
  // MA3 programmer steps (encoder bar step bar, board A2).
  { l: 'Next Step', act: () => engine.fire({ cmd: 'phaser_step', move: 'next' }) },
  { l: 'Prev Step', act: () => engine.fire({ cmd: 'phaser_step', move: 'prev' }) },
  { l: 'All Steps', act: () => engine.fire({ cmd: 'phaser_step', move: 'all' }) },
  // Hold Step (latched): each preset tapped fills its own step.
  { l: 'Step', act: () => (ui.stepHeld = !ui.stepHeld) },
  // The focused value (calculator canvas, board D), e.g. the F1's Browse push:
  // a typed command line runs first; the open calculator takes Please;
  // else the calculator opens for the focused value.
  { l: 'Calc', act: () => (ui.line.trim() ? ui.run() : calc.req ? calc.please?.() : focus.cur ? focus.calc() : ui.run()) },
  // List cursor (lib/cursor.svelte.ts): taps the item under the cursor of the list used last (encoder push).
  { l: 'Cursor tap', act: () => { if (!cursor.press()) ui.echo = { text: 'Scroll or tap a list first: the list cursor works in the list used last', error: false }; } },
  { l: 'Cursor down', act: () => { cursor.turn(1); } },
  { l: 'Cursor up', act: () => { cursor.turn(-1); } },
  { l: 'Focus next', act: () => focus.step(1) },
  { l: 'Focus prev', act: () => focus.step(-1) },
  { l: 'Fine', act: () => (ui.resolution = ui.resolution === 'fine' ? 'coarse' : 'fine') },
  // The command section as a pop-up (same as Keys on the command line).
  { l: 'Keys pop-up', act: () => keysPopup.toggle() },
  // Keyboard shortcuts on/off (ShCuts on the command line, F10).
  { l: 'Shortcuts', act: () => shortcuts.toggle() },
];

export const commandKey = (label: string) => [...COMMAND_KEYS, ...CONTROLLER_KEYS].find((k) => k.l === label);
