// Command key lights: one rule for the on-screen keys and every
// controller button bound to a key (the engine passes them on, see
// pult_core::input::Light). Pure: the console state in, a light per key
// out, so it can move into the engine with the command line one day.

export type Light = 'off' | 'dim' | 'on' | 'blink';

export interface LightState {
  /** The typed command line. */
  line: string;
  /** The programmer holds values (something to store or clear). */
  values: boolean;
  /** Inactive values still on stage (after the second Clear). */
  inactive?: boolean;
  /** Fixtures are selected. */
  selection: boolean;
  /** A pop-up is open (Clear closes it). */
  popup?: boolean;
  blind?: boolean;
  preview?: boolean;
  highlight?: boolean;
  freeze?: boolean;
}

/** Keys that start a command: lit while the typed line is that command. */
const COMMANDS: Record<string, string> = {
  Store: 'store', Update: 'update', Delete: 'delete', Label: 'label', Assign: 'assign', Goto: 'goto',
  Edit: 'edit', Copy: 'copy', Move: 'move',
};

const MODES: Record<string, 'blind' | 'preview' | 'highlight' | 'freeze'> = {
  Blind: 'blind', Prvw: 'preview', Highlt: 'highlight', Freeze: 'freeze',
};

/** The light of command key `label`. Keys without a rule are dim. */
export function keyLight(label: string, s: LightState): Light {
  const typed = s.line.trim();
  const command = typed.split(/\s+/)[0]?.toLowerCase() ?? '';
  if (label === 'Please') return typed ? 'blink' : 'dim';
  if (label === 'Clear') return typed || s.values || s.selection || s.inactive || s.popup ? 'on' : 'dim';
  if (label in COMMANDS) {
    if (command === COMMANDS[label]) return 'on';
    // Something to store: MA3 users press Store next.
    if ((label === 'Store' || label === 'Update') && !typed && s.values) return 'on';
    return 'dim';
  }
  const mode = MODES[label];
  if (mode) return s[mode] ? 'on' : 'dim';
  return 'dim';
}

export function keyLights(labels: Iterable<string>, s: LightState): Record<string, Light> {
  const out: Record<string, Light> = {};
  for (const l of labels) out[l] = keyLight(l, s);
  return out;
}
