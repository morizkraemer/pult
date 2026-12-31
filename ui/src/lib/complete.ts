// Command completion (command line and macro lines): what can come next after
// the text typed so far. Only suggestions; Enter always runs the line as typed.
import { presetAddress } from './types';
import type { Show } from './types';
import { WORDS } from './commandline';

export interface Suggestion { /** Put in place of the last word. */ word: string; /** The object's name. */ name?: string }
export interface Pools { show: Show | null | undefined; macros: { id: number; name: string }[]; views: { id: number; name: string }[]; sequence: number | null }

const OBJECTS = ['Group', 'Fixture', 'Preset', 'Sequence', 'Cue', 'Executor', 'Macro', 'MAtricks', 'Page', 'View', 'Layout', 'Appearance', 'Master', 'Shape'];
const VERBS = ['Store', 'Go', 'Goto', 'Off', 'Clear', 'Delete', 'Edit', 'Label', 'Assign', 'Copy', 'Move', 'Update', 'Select', 'Load', 'Pause', 'GoBack', 'Release', 'Highlight', 'Blind', 'Preview',
  'Freeze', 'ProgTime', 'Oops', 'Stomp', 'Align', 'Invert', 'Block', 'Unblock', 'Lock', 'Unlock', 'Learn', 'Cook', 'Set', 'Fix', 'Next', 'Prev', 'At'];
// Verbs that work on an object, so an object follows them.
const TAKES = new Set(['store', 'go', 'goto', 'off', 'delete', 'edit', 'label', 'assign', 'copy', 'move', 'update', 'select', 'load', 'pause', 'goback', 'block', 'unblock', 'lock', 'unlock', 'learn', 'cook', 'set', 'fix']);
const AFTER = ['At', 'Thru', '+', '-', 'Fade', 'Delay'];
const VALUES = ['Preset', 'Full', 'Zero', 'Default'];

const what = (w: string) => { const x = WORDS[w.toLowerCase()]; return x?.obj ?? x?.verb ?? x?.word; };

/** The pool behind an object keyword, as number and name. */
function pool(kind: string, p: Pools): Suggestion[] {
  const s = p.show, of = (l?: { id: number; name: string }[]) => (l ?? []).map((x) => ({ word: String(x.id), name: x.name }));
  switch (kind) {
    case 'fixture': return of(s?.fixtures);
    case 'group': return of(s?.groups);
    case 'preset': return (s?.presets ?? []).map((x) => ({ word: presetAddress(x), name: x.name }));
    case 'sequence': return of(s?.sequences);
    case 'cue': return (s?.sequences.find((x) => x.id === p.sequence)?.cues ?? []).map((c) => ({ word: String(c.number), name: c.name }));
    case 'executor': return (s?.executors ?? []).filter((x) => x.assignment !== 'empty').map((x) => ({ word: `${x.page}.${x.slot}`, name: typeof x.assignment === 'object' && 'sequence' in x.assignment ? s?.sequences.find((q) => q.id === (x.assignment as { sequence: number }).sequence)?.name : undefined }));
    case 'matricks': return of(s?.matricks);
    case 'appearance': return of(s?.appearances);
    case 'macro': return of(p.macros);
    case 'view': return of(p.views);
    default: return [];
  }
}

/** Suggestions for a line whose caret is at its end; `from` is where the word being typed starts. */
export function complete(line: string, p: Pools, macro = false): { from: number; list: Suggestion[] } {
  const from = line.search(/\S*$/), typed = line.slice(from), t = typed.toLowerCase();
  const before = line.slice(0, from).trim().split(/\s+/).filter(Boolean), last = before.at(-1) ?? '', prev = what(last);
  const none = { from, list: [] };
  if ((line.match(/"/g)?.length ?? 0) % 2 || (!typed && !before.length)) return none;
  const words = (l: string[]) => l.filter((w) => w.toLowerCase().startsWith(t) || (!!t && what(t) !== undefined && what(t) === what(w))).map((word) => ({ word }));
  // The object the line is on: "Group", "Group 1 Thru", "Group 1 +".
  const obj = prev && WORDS[last.toLowerCase()]?.obj ? prev : ['thru', '+', '-'].includes(prev ?? '') ? before.map((w) => WORDS[w.toLowerCase()]?.obj).filter(Boolean).at(-1) : undefined;
  let list: Suggestion[];
  if (obj && prev !== undefined) list = pool(obj, p).filter((x) => x.word.startsWith(t) || (/[a-z]/.test(t) && x.name?.toLowerCase().split(/\s+/).some((w) => w.startsWith(t))));
  else if (!before.length) list = words([...OBJECTS.slice(0, 6), ...VERBS, ...OBJECTS.slice(6), ...(macro ? ['Wait'] : [])]);
  else if (prev === 'at') list = words([...VALUES, ...OBJECTS.filter((w) => w !== 'Preset')]);
  else if (TAKES.has(last.toLowerCase()) || (prev && TAKES.has(prev))) list = words(OBJECTS);
  else if (/^[\d.]+$/.test(last)) list = words(before.length === 1 ? ['Thru', '+', 'At'] : AFTER);
  else return none;
  // Nothing left to complete: the word stands there in full.
  if (list.length === 1 && list[0].word.toLowerCase() === t) return none;
  return { from, list };
}

/** What the line shows faintly after the typed text: the rest of the word, or
 * the whole word (`swap`) when it takes the place of what is typed (a short form, a name). */
export function ghost(typed: string, s: Suggestion): { rest: string; swap: boolean } {
  const swap = !s.word.toLowerCase().startsWith(typed.toLowerCase());
  return { rest: swap ? s.word : s.word.slice(typed.length), swap };
}

/** The suggestions the line steps through: a keyword that is typed in full has nothing to show. */
export const inline = (typed: string, list: Suggestion[]) => list.filter((s) => s.name || s.word.toLowerCase() !== typed.toLowerCase());
