// The command keys: on screen (CommandKeys) and from controllers bound to
// `Key · <label>` in Input mapping. One list so both do the same thing.
// Prev / Next / All step through the selection; Clear is MA3's three steps.

import { engine } from './engine.svelte';
import { ui } from './ui.svelte';

export type CommandKey = { l: string; kind?: 'obj' | 'num' | 'go'; act: () => void };

const w = (word: string) => () => ui.type(word);
const fire = (cmd: string) => () => engine.fire({ cmd });

export const COMMAND_KEYS: CommandKey[] = [
  { l: 'Fixture', kind: 'obj', act: w('Fixture') }, { l: 'Group', kind: 'obj', act: w('Group') }, { l: 'Preset', kind: 'obj', act: w('Preset') },
  { l: 'Phaser', kind: 'obj', act: w('Phaser') }, { l: 'Sequ', kind: 'obj', act: w('Sequence') },
  { l: 'Cue', kind: 'obj', act: w('Cue') }, { l: 'Exec', kind: 'obj', act: w('Executor') }, { l: 'Page', kind: 'obj', act: w('Page') },
  { l: 'Store', act: w('Store') }, { l: 'Update', act: w('Update') },
  { l: 'Delete', act: w('Delete') }, { l: 'Label', act: w('Label') }, { l: 'Assign', act: w('Assign') }, { l: 'Goto', act: w('Goto') },
  { l: 'Esc', act: () => (ui.line = '') },
  { l: '7', kind: 'num', act: w('7') }, { l: '8', kind: 'num', act: w('8') }, { l: '9', kind: 'num', act: w('9') }, { l: '+', act: w('+') }, { l: 'Thru', act: w('Thru') },
  { l: '4', kind: 'num', act: w('4') }, { l: '5', kind: 'num', act: w('5') }, { l: '6', kind: 'num', act: w('6') }, { l: '-', act: w('-') }, { l: 'At', act: w('At') },
  { l: '1', kind: 'num', act: w('1') }, { l: '2', kind: 'num', act: w('2') }, { l: '3', kind: 'num', act: w('3') }, { l: '.', kind: 'num', act: w('.') }, { l: 'Full', act: () => { ui.type('Full'); ui.run(); } },
  { l: '0', kind: 'num', act: w('0') }, { l: 'Prev', act: fire('select_prev') }, { l: 'Next', act: fire('select_next') }, { l: 'All', act: fire('select_all') },
  { l: 'Oops', act: () => (ui.line.trim() ? ui.backspace() : ui.run('Oops')) },
  { l: 'Go-', act: w('Go-') }, { l: 'Off', act: w('Off') }, { l: 'Pause', act: w('Pause') }, { l: 'Go+', act: w('Go+') },
  // MA3: Clear empties a typed command line first, then the programmer.
  { l: 'Clear', act: () => (ui.line.trim() ? (ui.line = '') : engine.fire({ cmd: 'clear' })) },
  { l: 'Please', kind: 'go', act: () => ui.run() },
];

/** Keys only a controller has (the screen has its own buttons for these). */
export const CONTROLLER_KEYS: CommandKey[] = [
  { l: 'Feature +', act: () => ui.stepFeatureGroup(1) },
  { l: 'Feature -', act: () => ui.stepFeatureGroup(-1) },
];

export const commandKey = (label: string) => [...COMMAND_KEYS, ...CONTROLLER_KEYS].find((k) => k.l === label);
