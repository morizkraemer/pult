// A small MA3-style command line. `parse` turns text into a structured
// command; `plan` turns that into engine API calls using the current show
// and state. Both are pure so they can be tested without an engine.

import type { ViewAction } from './layout';
import { parseSplitTime, type SplitTime } from './calcParse';
export { parseSplitTime, type SplitTime };
import { TRANSITIONS } from './matricks';
import { NO_MATRICKS, toMatricks, PRESET_POOLS, presetAddress, type Align, type Command, type Executor, type FixtureId, type Matricks, type PresetKind, type Preset, type Sequence, type Show } from './types';
import { MAX_PAGE, visibleExecutor } from './executors';
import { allSlots, readControllers } from './controllers';
import { readLayouts } from './layouts';
import { POOLS, isPool, poolItems, shiftMoves, netMoves, multiMoves, copyPairs, expandSlots, type CopyOption, type Follow, type PoolAction, type PoolKind, type UiPools } from './pools';
export { shiftMoves, type CopyOption };
import { FEATURE_GROUPS } from './attributes';
import { cellCount, fid, isCell, modeOf, parts, unitExists } from './fixtureId';
import { presetPhaser } from './phaser';
import { staticContent } from './presetSteps';
import { emptyShape } from './shapes';

export type ObjectKind = 'fixture' | 'group' | 'preset' | 'sequence' | 'cue' | 'executor' | 'page' | 'view' | 'viewbutton' | 'macro' | 'shape' | 'layout' | 'master' | 'matricks' | 'appearance';
export type Verb =
  | 'store' | 'update' | 'delete' | 'label' | 'assign' | 'go' | 'goback' | 'off' | 'pause' | 'goto' | 'load'
  | 'clear' | 'oops' | 'edit' | 'copy' | 'move' | 'blind' | 'highlight' | 'freeze' | 'preview' | 'progtime'
  | 'release' | 'invert' | 'align' | 'aligntransition' | 'block' | 'unblock' | 'fix' | 'cook' | 'stomp' | 'learn' | 'speed1' | 'rate1' | 'set' | 'lock' | 'unlock';

/** One number or a range; `sign` -1 removes from a selection. */
export interface Span { from: string; to?: string; sign: 1 | -1 }
export interface ObjRef { kind: ObjectKind; spans: Span[] }
/** A preset as the engine takes it: id (3) or pool address ("4.3"). */
export type PresetRef = number | string;
/** `At 0 Thru 100` fans: `to` is the level of the last fixture. */
export type AtValue = { level: number; to?: number; raw?: string } | { preset: PresetRef } | { release: true } | { default: true };
/** `Fade 3` / `Delay 0 Thru 2`; no `from` = take the timing away. */
export interface Timing { from?: number; to?: number }

export interface Parsed {
  verb?: Verb;
  objects: ObjRef[];
  at?: AtValue;
  /** Second object after At, for `Assign Sequence 3 At Executor 5`. */
  atObject?: ObjRef;
  /** `Copy Cue 1 At Sequence 2 Cue 5`: the target cue's sequence. */
  atSequence?: ObjRef;
  label?: string;
  options: string[];
  /** MA3 `Store Default` (/Remove): the selection's own default values. */
  storeDefault?: boolean;
  /** `Fixture 301 Patch 1.15`: the address after Patch ("1.15", "15", or "-" to unpatch). */
  patch?: string;
  /** `Attribute "Pan" At 50`: At sets this attribute instead of Dimmer. */
  attribute?: string;
  /** `If Group 2`: keep only fixtures that are also in this object. */
  ifObject?: ObjRef;
  fade?: Timing;
  delay?: Timing;
  /** MA3 CueFade / CueDelay (`Cue 3 CueFade 0/5`; `Cue 3 Fade 0/5` too). */
  cueFade?: SplitTime;
  cueDelay?: SplitTime;
  /** MA3 Change Phase: `Phase 0 Thru 270` on the selection's phasers; `Phase Reset`. */
  phase?: Timing & { reset?: boolean };
  /** `Align >`: the Align symbol typed after Align. */
  align?: string;
  /** `AlignTransition "Sinus"`: the name, number, Next or Previous typed after it. */
  transition?: string;
  /** `Stomp FeatureGroup "Position"`: only that feature group's attributes. */
  feature?: string;
  /** `Page +` / `Page -`: step from the current page. */
  step?: 1 | -1;
  /** MA3 programmer steps: `Next Step`, `Prev Step`, `Step 3`, `Step All`, `Delete Step 2`. */
  phaserStep?: { move: 'next' | 'prev' | 'all' } | { goto: number };
  /** MA3 `Master 3.1 At BPM 120`: the speed readout after At. */
  bpm?: number;
  /** Selection grid lines (MA3): `Down`, `Up`, `GridStore`, `Grid 0 / 2`, `Grid 0 Thru 3 / 1`, `Grid "New Line"`. */
  grid?: { down?: true; up?: true; store?: true; at?: GridArea; mode?: 'append_x' | 'new_line' | 'none' };
  /** MA3 `Set Cue 3 Property "Assert" "X-Assert"`: one property and its value. */
  property?: { name: string; value: string };
  /** MA3 Help: the words after it (a search). */
  help?: string;
  /** `Output On` / `Output Off`: the DMX output switch (Pult's own; MA3 has Enable Output in its DMX protocol menus). */
  output?: boolean;
}

type GridCellNo = [number, number, number];
/** A cell, or an area between two cells. */
interface GridArea { x: number; y: number; z: number; to?: GridCellNo }

/** MA3 `Grid 2/2/1`, `Grid 2/2 Thru 4/4` and `Grid 1 Thru 3 / 2` (each axis with its own Thru); axes left out are 0. */
function gridArea(text: string): GridArea | null {
  const cell = (t: string): GridCellNo | null => {
    const n = t.trim().split(/\s*\/\s*|\s+/);
    if (n.length > 3 || !n.every((v) => /^-?\d+$/.test(v))) return null;
    return [Number(n[0]), Number(n[1] ?? 0), Number(n[2] ?? 0)];
  };
  const area = (a: GridCellNo, b: GridCellNo): GridArea => ({ x: a[0], y: a[1], z: a[2], ...(a.some((v, i) => v !== b[i]) ? { to: b } : {}) });
  const thru = /\s+(?:thru|thr|th|t)\s+/i;
  const whole = text.split(thru);
  if (whole.length === 1) { const c = cell(text); return c && area(c, c); }
  if (whole.length === 2) {
    const [a, b] = [cell(whole[0]), cell(whole[1])];
    if (a && b && whole.every((t) => t.trim().split(/\s*\/\s*|\s+/).length > 1)) return area(a, b);
  }
  const axes = text.split('/').map((t) => t.trim().split(thru));
  if (axes.length > 3 || !axes.every((r) => r.length <= 2 && r.every((v) => /^-?\d+$/.test(v)))) return null;
  const end = (k: 0 | 1) => [0, 1, 2].map((i) => Number(axes[i]?.[k] ?? axes[i]?.[0] ?? 0)) as GridCellNo;
  return area(end(0), end(1));
}

/** The selection grid's own short lines, which are whole lines on their own. */
function gridLine(text: string): Parsed['grid'] | null {
  const t = text.trim();
  if (/^down$/i.test(t)) return { down: true };
  // Only a bare "Up": "Up Cue 3" stays Update (MA3 short form).
  if (/^up$/i.test(t)) return { up: true };
  if (/^(gridstore|grids|gs)$/i.test(t)) return { store: true };
  const at = /^grid\s/i.test(t) ? gridArea(t.slice(5)) : null;
  if (at) return { at };
  const m = /^grid\s+"?\s*(append ?x|new ?line|none)\s*"?$/i.exec(t);
  if (m) { const w = m[1].toLowerCase().replace(' ', ''); return { mode: w === 'appendx' ? 'append_x' : w === 'newline' ? 'new_line' : 'none' }; }
  return null;
}

// Words the operator may type, with MA3's usual short forms.
export const WORDS: Record<string, { obj?: ObjectKind; verb?: Verb; word?: string }> = {};
const add = (names: string[], v: { obj?: ObjectKind; verb?: Verb; word?: string }) =>
  names.forEach((n) => (WORDS[n] = v));
// MA3: Fix is its own keyword (latch executors on every page); Fixture is Fi / F.
add(['fixture', 'fi', 'f'], { obj: 'fixture' });
// MA3 Select: Select Sequence 3, Select Executor 1.5 (same as the object on its own).
add(['select', 'sel'], { word: 'select' });
add(['fix'], { verb: 'fix' });
add(['group', 'gro', 'gr', 'g'], { obj: 'group' });
add(['preset', 'pre', 'pr', 'p'], { obj: 'preset' });
add(['sequence', 'sequ', 'seq', 'sq'], { obj: 'sequence' });
add(['cue', 'cu', 'c'], { obj: 'cue' });
add(['executor', 'exec', 'exe', 'ex', 'e'], { obj: 'executor' });
add(['page', 'pag', 'pa'], { obj: 'page' });
add(['view', 'vie', 'vi'], { obj: 'view' });
add(['viewbutton', 'viewbut', 'viewb', 'vb'], { obj: 'viewbutton' });
add(['macro', 'mac', 'ma'], { obj: 'macro' });
add(['shape', 'shap', 'sha'], { obj: 'shape' });
add(['layout', 'layo', 'lay'], { obj: 'layout' });
// MA3 MAtricks pool: MAtricks 3 calls, Store / Delete / Label MAtricks 3.
add(['matricks', 'matrick', 'matr', 'mtx'], { obj: 'matricks' });
// MA3 Master 3.n = speed master n (only speed masters so far).
add(['master', 'mast', 'mas'], { obj: 'master' });
// MA3 Appearance (short form Ap): Assign Appearance 3 At Group 1, Edit / Delete / Label Appearance 3.
add(['appearance', 'appearanc', 'appear', 'appea', 'app', 'ap'], { obj: 'appearance' });
add(['learn', 'lea'], { verb: 'learn' });
// MA3 Speed1 (short Spee) / Rate1: back to 60 BPM / 1:1, fader in the middle.
add(['speed1', 'spee'], { verb: 'speed1' });
add(['rate1'], { verb: 'rate1' });
add(['bpm'], { word: 'bpm' });
add(['store', 'sto', 'st'], { verb: 'store' });
add(['update', 'upd', 'up'], { verb: 'update' });
add(['delete', 'del', 'de'], { verb: 'delete' });
add(['label', 'lab', 'la'], { verb: 'label' });
add(['assign', 'ass', 'as'], { verb: 'assign' });
add(['go', 'go+', 'goplus'], { verb: 'go' });
add(['go-', 'goback', 'back'], { verb: 'goback' });
add(['off'], { verb: 'off' });
add(['pause'], { verb: 'pause' });
add(['goto'], { verb: 'goto' });
add(['load', 'loa'], { verb: 'load' });
add(['clear', 'clr'], { verb: 'clear' });
add(['oops'], { verb: 'oops' });
add(['edit', 'edi', 'ed'], { verb: 'edit' });
add(['patch', 'pat'], { word: 'patch' });
add(['copy', 'cop', 'co'], { verb: 'copy' });
add(['move', 'mov', 'mo'], { verb: 'move' });
add(['blind', 'bli'], { verb: 'blind' });
add(['highlight', 'highlt', 'high', 'hi'], { verb: 'highlight' });
add(['freeze', 'frz'], { verb: 'freeze' });
add(['preview', 'prvw'], { verb: 'preview' });
add(['progtime', 'programmertime', 'ptime'], { verb: 'progtime' });
add(['release', 'rel'], { verb: 'release' });
add(['invert', 'inv'], { verb: 'invert' });
add(['align', 'ali'], { verb: 'align' });
add(['aligntransition', 'alignt'], { verb: 'aligntransition' });
add(['block', 'blo'], { verb: 'block' });
add(['unblock', 'unb'], { verb: 'unblock' });
add(['cook'], { verb: 'cook' });
// MA3 Lock / Unlock (pool objects); Pult locks views, presets and shapes so far.
add(['lock', 'loc'], { verb: 'lock' });
add(['unlock', 'unl'], { verb: 'unlock' });
add(['set'], { verb: 'set' });
add(['property', 'prop'], { word: 'property' });
add(['stomp', 'stom'], { verb: 'stomp' });
add(['featuregroup', 'feature', 'fg'], { word: 'feature' });
add(['attribute', 'attr', 'att'], { word: 'attribute' });
add(['if'], { word: 'if' });
add(['fade', 'fad'], { word: 'fade' });
add(['delay', 'dela', 'dly'], { word: 'delay' });
// MA3 CueFade / CueDelay; Time is MA3's Time key with its target on Cue.
add(['cuefade', 'cuef', 'time'], { word: 'cuefade' });
add(['cuedelay', 'cued'], { word: 'cuedelay' });
add(['phase', 'pha'], { word: 'phase' });
add(['step', 'ste'], { word: 'step' });
add(['next', 'nxt'], { word: 'next' });
add(['prev', 'previous', 'prv'], { word: 'prev' });
add(['default', 'def'], { word: 'default' });
add(['at', '@'], { word: 'at' });
add(['thru', 'through', 't'], { word: 'thru' });
add(['full'], { word: 'full' });
add(['zero'], { word: 'zero' });
add(['+'], { word: '+' });
add(['-'], { word: '-' });

/** Keys that put a function keyword (MA3: the verbs) on the command line. */
const KEY_FUNCTIONS = new Set<Verb>(['store', 'update', 'delete', 'label', 'assign', 'goto', 'edit', 'copy', 'move', 'release', 'invert', 'align', 'block', 'unblock', 'stomp', 'progtime', 'preview', 'go', 'goback', 'off', 'pause', 'fix', 'cook', 'learn']);
/** MA3 double presses that Pult has a keyword for: Assign Assign = Label.
 * (MA3 also has Delete Delete = Remove, Copy Copy = Paste, Move Move =
 * Exchange, Edit Edit = EditSetting; Pult has none of those yet, so a
 * second press leaves the keyword as it is.) */
const DOUBLE_PRESS: Partial<Record<Verb, string>> = { assign: 'Label' };

/**
 * A function key pressed with `line` on the command line. As on MA3 / dot2, a
 * function keyword is there only once: when the line is nothing but one
 * function keyword, another function key replaces it, and the same key
 * again gives its double-press keyword (or leaves it). Otherwise the word is
 * appended (Fixture 1 Release, Store Cue 1 Fade). Returns the new line.
 */
export function pressFunction(line: string, word: string): string {
  const toks = tokenize(line);
  const cur = toks.length === 1 ? WORDS[toks[0].toLowerCase()]?.verb : undefined;
  const next = WORDS[word.toLowerCase()]?.verb;
  if (cur && next && KEY_FUNCTIONS.has(cur) && KEY_FUNCTIONS.has(next)) return cur === next ? DOUBLE_PRESS[cur] ?? toks[0] : word;
  return line.trim() ? `${line.trimEnd()} ${word}` : word;
}

export function tokenize(text: string): string[] {
  const out: string[] = [];
  const re = /"([^"]*)"|(\S+)/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(text))) {
    if (m[1] !== undefined) { out.push('"' + m[1]); continue; }
    // Split "1+3" and "1-3" into separate tokens, but keep "go+" / "go-" and "/merge".
    let t = m[2];
    if (/^go[+-]$/i.test(t) || t.startsWith('/')) { out.push(t); continue; }
    out.push(...t.split(/([+])/).filter(Boolean).flatMap((x) => (/^\d/.test(x) ? x.split(/(-)/) : [x])).filter(Boolean));
  }
  return out;
}

export function parse(text: string): Parsed {
  // MA3 Help, Help Store, Help Move in black: the rest of the line is a search.
  const hm = /^\s*help\b\s*(.*)$/i.exec(text);
  if (hm) return { objects: [], options: [], help: hm[1].replace(/"/g, '').trim() };
  const om = /^\s*output\s+(on|off)\s*$/i.exec(text);
  if (om) return { objects: [], options: [], output: om[1].toLowerCase() === 'on' };
  const g = gridLine(text);
  if (g) return { objects: [], options: [], grid: g };
  const toks = tokenize(text);
  const p: Parsed = { objects: [], options: [] };
  let i = 0;
  let afterAt = false;
  let afterIf = false;
  let current: ObjRef | null = null;
  let pendingSign: 1 | -1 = 1;
  let signPending = false;
  const num = (t: string | undefined) => t !== undefined && /^\d+(\.\d+)?$/.test(t);

  while (i < toks.length) {
    const raw = toks[i];
    const t = raw.toLowerCase();
    // Set <object> Property "Name" Value (MA3; the word Property may be left out).
    if (p.verb === 'set' && p.objects.length && (WORDS[t]?.word === 'property' || raw.startsWith('"'))) {
      const j = WORDS[t]?.word === 'property' ? i + 1 : i;
      const unq = (x: string) => (x.startsWith('"') ? x.slice(1) : x);
      if (toks[j] === undefined) throw new Error('Property needs a name, such as Set Cue 3 Property "Assert" "Assert"');
      p.property = { name: unq(toks[j]), value: toks.slice(j + 1).map(unq).join(' ') };
      break;
    }
    // MA3 OffCue by its name: Sequence 1 Cue "OffCue" CueFade 3 sets the off fade.
    // (Not Cue Off: Off is a keyword in MA3.)
    if (current?.kind === 'cue' && !current.spans.length && /^"off ?cue$/i.test(raw)) {
      current.spans.push({ from: 'off', sign: 1 }); i++; continue;
    }
    if (raw.startsWith('"')) { p.label = raw.slice(1); i++; continue; }
    if (t.startsWith('/')) { p.options.push(t.slice(1)); i++; continue; }
    // Label Group 3 MA wash: once the object has its number, the rest is the
    // name, even where it starts with a word such as MA (Macro).
    const lastObj = p.objects[p.objects.length - 1];
    // Only Thru / + / - followed by a number still extend the object, so
    // names such as "Full stage", "T bar" or "At front" work too.
    const op = WORDS[t]?.word;
    const extends_ = (op === 'thru' || op === '+' || op === '-') && num(toks[i + 1]);
    // Label Sequence 2 Cue 3: a cue of that sequence (the Cue Sheet's tap).
    const cueOfSeq = lastObj?.kind === 'sequence' && WORDS[t]?.obj === 'cue' && num(toks[i + 1]);
    if (p.verb === 'label' && p.label === undefined && lastObj?.spans.length && !num(t) && !extends_ && !cueOfSeq) {
      p.label = toks.slice(i).join(' '); break;
    }
    const w = WORDS[t];
    if (w?.word === 'select' && i === 0) {
      if (!WORDS[toks[1]?.toLowerCase()]?.obj && !num(toks[1])) throw new Error('Select needs an object, such as Select Sequence 3');
      i++; continue;
    }
    // At Release: the selection's attributes go back to default.
    if (afterAt && !p.at && w?.verb === 'release') { p.at = { release: true }; i++; continue; }
    // MA3 At Default: the selection's own default values into the programmer.
    if (afterAt && !p.at && w?.word === 'default') { p.at = { default: true }; i++; continue; }
    // MA3 Store Default: the programmer's values become the fixtures' defaults.
    if (p.verb === 'store' && !p.objects.length && w?.word === 'default') { p.storeDefault = true; i++; continue; }
    // A bare Release / Invert / Align after a selection acts on it.
    if (w?.verb && (w.verb === 'release' || w.verb === 'invert' || w.verb === 'align' || w.verb === 'stomp') && !p.verb && !afterAt && p.objects.length) {
      p.verb = w.verb; current = null; i++;
      if (w.verb === 'align' && /^(\/|<|>|><|<>|off)$/i.test(toks[i] ?? '')) { p.align = toks[i].toLowerCase(); i++; }
      continue;
    }
    if (w?.verb) {
      if (p.verb || p.objects.length) throw new Error(`"${raw}" must come first`);
      p.verb = w.verb; i++;
      if (w.verb === 'align' && /^(\/|<|>|><|<>|off)$/i.test(toks[i] ?? '')) { p.align = toks[i].toLowerCase(); i++; }
      if (w.verb === 'aligntransition' && toks[i] !== undefined) { p.transition = toks[i].replace(/^"/, '').toLowerCase(); i++; }
      continue;
    }
    if (w?.word === 'feature') {
      const n = toks[i + 1];
      if (n === undefined) throw new Error('FeatureGroup needs a name, such as FeatureGroup "Position"');
      p.feature = n.startsWith('"') ? n.slice(1) : n;
      current = null; i += 2; continue;
    }
    if (w?.word === 'attribute') {
      const n = toks[i + 1];
      if (n === undefined) throw new Error('Attribute needs a name, such as Attribute "Pan"');
      p.attribute = n.startsWith('"') ? n.slice(1) : n;
      current = null; i += 2; continue;
    }
    if (w?.word === 'if') {
      if (afterAt) throw new Error('If comes before At');
      afterIf = true; current = null; i++;
      const o = WORDS[toks[i]?.toLowerCase()]?.obj;
      if (!o && !num(toks[i])) throw new Error('If needs a group or fixtures, such as If Group 2');
      if (num(toks[i])) { current = { kind: 'fixture', spans: [] }; p.ifObject = current; }
      continue;
    }
    // MA3 programmer steps: Next Step / Prev Step, Step 3, Step All.
    if ((w?.word === 'next' || w?.word === 'prev') && WORDS[toks[i + 1]?.toLowerCase()]?.word === 'step') {
      p.phaserStep = { move: w.word }; current = null; i += 2; continue;
    }
    if (w?.word === 'step') {
      const n = toks[i + 1];
      if (num(n) && !n!.includes('.') && parseInt(n!) >= 1) { p.phaserStep = { goto: parseInt(n!) }; i += 2; }
      else if (/^all$/i.test(n ?? '')) { p.phaserStep = { move: 'all' }; i += 2; }
      else throw new Error('Step needs a number, such as Step 2, or Step All');
      current = null; continue;
    }
    if (w?.word === 'phase') {
      const tm: Timing & { reset?: boolean } = {};
      i++;
      if (/^reset$/i.test(toks[i] ?? '')) { tm.reset = true; i++; }
      else if (num(toks[i])) {
        tm.from = parseFloat(toks[i]); i++;
        if (WORDS[toks[i]?.toLowerCase()]?.word === 'thru') {
          if (!num(toks[i + 1])) throw new Error('Phase … Thru needs degrees on both sides');
          tm.to = parseFloat(toks[i + 1]); i += 2;
        }
      } else throw new Error('Phase needs degrees, such as Phase 0 Thru 270, or Phase Reset');
      p.phase = tm; current = null; continue;
    }
    // Cue timing, MA3 split syntax in/out: Cue 3 CueFade 0/5. Fade / Delay
    // right after a cue mean the same.
    const cueWord = w?.word === 'cuefade' || w?.word === 'cuedelay'
      || ((w?.word === 'fade' || w?.word === 'delay') && lastObj?.kind === 'cue' && !afterAt);
    if (cueWord) {
      const delay = w!.word === 'cuedelay' || w!.word === 'delay';
      let j = i + 1, text = '', got: SplitTime | null = null, used = i + 1;
      while (j < toks.length && j < i + 4) {
        text += toks[j]; j++;
        const t = parseSplitTime(text);
        if (t) { got = t; used = j; } else if (!/^[\d./\s]*$/.test(text)) break;
      }
      if (!got) throw new Error(`${delay ? 'CueDelay' : 'CueFade'} needs a time: 3, 0/5 (in/out), 2/ (in only) or /5 (out only)`);
      if (delay) p.cueDelay = got; else p.cueFade = got;
      i = used; current = null; continue;
    }
    if (w?.word === 'fade' || w?.word === 'delay') {
      const tm: Timing = {};
      i++;
      if (num(toks[i])) {
        tm.from = parseFloat(toks[i]); i++;
        if (WORDS[toks[i]?.toLowerCase()]?.word === 'thru') {
          if (!num(toks[i + 1])) throw new Error(`${w.word === 'fade' ? 'Fade' : 'Delay'} … Thru needs a time on both sides`);
          tm.to = parseFloat(toks[i + 1]); i += 2;
        }
      }
      p[w.word] = tm; current = null; continue;
    }
    // MA3: a preset right after a selection is applied to it, as if At
    // were typed ("Group 1 Preset 1.1"). This is also what a preset tile
    // tapped with "Group 1" still on the command line gives.
    if (w?.obj === 'preset' && !afterAt && !afterIf && !p.verb && p.objects.some((o) => o.kind === 'fixture' || o.kind === 'group')) {
      afterAt = true;
    }
    if (w?.obj) {
      // "Group 1 + Group 3" continues the same list, as "Group 1 + 3" does.
      if ((current as ObjRef | null)?.kind === w.obj && signPending) { signPending = false; i++; continue; }
      current = { kind: w.obj, spans: [] };
      // At Sequence 2 Cue 5 / At Cue 5 Sequence 2: a cue of another sequence.
      if (afterAt && p.atObject?.kind === 'sequence' && w.obj === 'cue') { p.atSequence = p.atObject; p.atObject = current; }
      else if (afterAt && p.atObject?.kind === 'cue' && w.obj === 'sequence' && !p.atSequence) p.atSequence = current;
      else if (afterAt) p.atObject = current;
      else if (afterIf && !p.ifObject) p.ifObject = current;
      else p.objects.push(current);
      // "- Fixture 3" / "Group 1 - Fixture 3": the sign belongs to the new object.
      if (!signPending) pendingSign = 1;
      i++; continue;
    }
    if (w?.word === 'at') {
      if (afterAt) throw new Error('At given twice');
      afterAt = true; current = null; i++;
      const n = toks[i]?.toLowerCase();
      if (n === 'bpm') {
        if (!num(toks[i + 1])) throw new Error('At BPM needs a number, such as Master 3.1 At BPM 120');
        p.bpm = parseFloat(toks[i + 1]); i += 2; continue;
      }
      if (n === 'full') { p.at = { level: 100 }; i++; }
      else if (n === 'zero') { p.at = { level: 0 }; i++; }
      else if (num(n)) { p.at = n!.includes('.') ? { level: parseFloat(n!), raw: n! } : { level: parseFloat(n!) }; i++; }
      // At 0 Thru 100: a fan across the selection.
      if (p.at && 'level' in p.at && WORDS[toks[i]?.toLowerCase()]?.word === 'thru') {
        const m = toks[i + 1]?.toLowerCase();
        if (m === 'full') p.at.to = 100;
        else if (m === 'zero') p.at.to = 0;
        else if (num(m)) p.at.to = parseFloat(m!);
        else throw new Error('At … Thru needs a level on both sides');
        i += 2;
      }
      continue;
    }
    if (w?.word === 'full' || w?.word === 'zero') {
      p.at = { level: w.word === 'full' ? 100 : 0 }; afterAt = true; i++; continue;
    }
    if (w?.word === 'patch') {
      const a = toks[i + 1];
      if (a === undefined || !(a === '-' || /^\d+(\.\d+)?$/.test(a))) throw new Error('Patch needs an address, such as Patch 1.15');
      p.patch = a; current = null; i += 2; continue;
    }
    // Page + / Page -: the next or previous page.
    if ((w?.word === '+' || w?.word === '-') && current?.kind === 'page' && !current.spans.length && !num(toks[i + 1])) {
      p.step = w.word === '+' ? 1 : -1; i++; continue;
    }
    if (w?.word === '+' || w?.word === '-') { pendingSign = w.word === '+' ? 1 : -1; signPending = true; i++; continue; }
    if (w?.word === 'thru') {
      const last = current?.spans[current.spans.length - 1];
      // Cue 3 Thru (MA3): open-ended, up to the last cue of the sequence.
      if (last && current?.kind === 'cue' && !num(toks[i + 1])) { last.to = 'Infinity'; i++; continue; }
      // Preset 4.3 Thru At 4.11, Group 5 Thru (MA3): to the last object of the pool.
      if (last && current && isPool(current.kind) && !num(toks[i + 1])) { last.to = 'Infinity'; i++; continue; }
      if (!last || !num(toks[i + 1])) throw new Error('Thru needs a number on both sides');
      last.to = toks[i + 1]; i += 2; continue;
    }
    if (num(t)) {
      // A bare number at the start means Fixture, as on MA3.
      if (!current) {
        if (p.ifObject) throw new Error('If takes one object, such as If Group 2');
        current = { kind: 'fixture', spans: [] };
        if (afterAt) p.atObject = current; else p.objects.push(current);
      }
      current.spans.push({ from: t, sign: pendingSign });
      pendingSign = 1; signPending = false; i++; continue;
    }
    // Label Group 3 Front wash: after the object, the rest is the name, so
    // a name typed without quotes (ABC keyboard after tapping a tile) works.
    if (p.verb === 'label' && p.objects.length && p.label === undefined) { p.label = toks.slice(i).join(' '); break; }
    throw new Error(`unknown word "${raw}"`);
  }

  // `At Preset 5` is a value, not an object.
  if (p.atObject?.kind === 'preset' && p.verb !== 'assign') {
    p.at = { preset: presetRef(p.atObject) };
    p.atObject = undefined;
  }
  return p;
}

/** Expands spans to a list of integers (fixture ids, group ids …). */
/** `Layout 1.5` or `Layout 1.5 Thru 1.8` (or `Thru 8`): elements of one layout. */
export function layoutElements(from: string, to?: string): { layout: number; e: number[] } {
  const [l, a] = from.split('.').map(Number);
  if (!l || !a) throw new Error(`Layout ${from}: use layout.element, e.g. Layout 1.5`);
  let b = a;
  if (to) {
    const t = to.split('.').map(Number);
    if (t.length > 1 && t[0] !== l) throw new Error('Thru stays within one layout');
    b = t[t.length - 1];
  }
  const e: number[] = [];
  for (let n = Math.min(a, b); n <= Math.max(a, b); n++) e.push(n);
  return { layout: l, e };
}

export function expand(o: ObjRef): number[] {
  const out: number[] = [];
  for (const s of o.spans) {
    const a = parseInt(s.from), b = s.to ? parseInt(s.to) : a;
    const lo = Math.min(a, b), hi = Math.max(a, b);
    const run: number[] = [];
    for (let n = lo; n <= hi; n++) run.push(n);
    if (b < a) run.reverse();
    if (s.sign === 1) for (const n of run) { if (!out.includes(n)) out.push(n); }
    else for (const n of run) { const k = out.indexOf(n); if (k >= 0) out.splice(k, 1); }
  }
  return out;
}

/**
 * Fixture ids a fixture object names, with cells: "301" is the fixture,
 * "301.3" a cell; "301.1 Thru 301.5" and "301.1 Thru 5" are cells 1 to 5;
 * "1 Thru 4" are fixtures. Cells are checked against the show when given.
 */
export function expandFixtures(o: ObjRef, show?: Show): FixtureId[] {
  const out: FixtureId[] = [];
  const key = (x: FixtureId) => String(x);
  for (const s of o.spans) {
    const a = parts(s.from.includes('.') ? s.from : parseInt(s.from));
    let run: FixtureId[] = [];
    if (s.to === undefined) run = [fid(a.fixture, a.cell)];
    else if (a.cell === 0 && !s.to.includes('.')) {
      const b = parseInt(s.to);
      for (let n = Math.min(a.fixture, b); n <= Math.max(a.fixture, b); n++) run.push(n);
      if (b < a.fixture) run.reverse();
    } else {
      // Cell range inside one fixture.
      const b = s.to.includes('.') ? parts(s.to) : { fixture: a.fixture, cell: parseInt(s.to) };
      if (b.fixture !== a.fixture) throw new Error('a cell range stays inside one fixture, such as 301.1 Thru 301.5');
      if (a.cell === 0 && show) a.cell = 1;
      for (let c = Math.min(a.cell, b.cell); c <= Math.max(a.cell, b.cell); c++) run.push(fid(a.fixture, c));
      if (b.cell < a.cell) run.reverse();
      if (show) {
        const n = cellCount(modeOf(show, a.fixture));
        run = run.filter((x) => parts(x).cell <= n);
      }
    }
    for (const x of run) {
      const k = out.findIndex((y) => key(y) === key(x));
      if (s.sign === 1 && k < 0) out.push(x);
      if (s.sign === -1 && k >= 0) out.splice(k, 1);
    }
  }
  return out;
}

/** "4.3" stays an address string, "3" is an id. */
export function presetRef(o: ObjRef): PresetRef {
  if (o.spans.length !== 1 || o.spans[0].to) throw new Error('give one preset, such as 4.3');
  const t = o.spans[0].from;
  return t.includes('.') ? t : parseInt(t);
}

function single(o: ObjRef | undefined): number {
  if (!o || o.spans.length !== 1 || o.spans[0].to) throw new Error(`give one ${o?.kind ?? 'object'} number`);
  return parseFloat(o.spans[0].from);
}

/** One pool slot number: whole, 1 and up. */
function poolId(o: ObjRef): number {
  const id = single(o);
  if (!Number.isInteger(id) || id < 1) throw new Error(`${isPool(o.kind) ? POOLS[o.kind].word : o.kind} 1 and up`);
  return id;
}

/** The edit that makes an empty object in a free slot (MA3: Edit on an empty tile). */
function emptyObject(ctx: Context, kind: Exclude<PoolKind, 'preset'> | 'page', id: number): Command[] {
  const edit = (op: string, f: Record<string, unknown>) => [{ cmd: 'edit', op, ...f } as Command];
  switch (kind) {
    case 'group': return edit('put_group', { group: { id, name: `Group ${id}`, fixtures: [] } });
    // Tracking on, as for a sequence made by Store.
    case 'sequence': return edit('put_sequence', { sequence: { id, name: `Sequence ${id}`, cues: [], tracking: true, wrap: true, off_fade: 0, auto_start: true, auto_stop: true } });
    case 'shape': return edit('put_shape', { shape: emptyShape(id) });
    case 'matricks': return edit('put_matricks', { matricks: { id, name: `MAtricks ${id}`, matricks: structuredClone(NO_MATRICKS) } });
    case 'appearance': return edit('put_appearance', { appearance: { id, name: `Appearance ${id}` } });
    case 'page': return edit('label_page', { page: id, name: '' });
    default: return []; // views, macros and layouts: the screen makes them
  }
}

/** An empty preset for a free address, in the Store settings' Preset Mode. */
function emptyPreset(ctx: Context, address: string, id: number): Preset {
  const [pool, number] = address.split('.').map(Number);
  const kind = PRESET_POOLS.find((x) => x.pool === pool)?.kind;
  if (!kind || !Number.isInteger(number) || number < 1) throw new Error(`no preset slot ${address}`);
  const mode = ctx.storeDefaults?.presetMode;
  return { id, name: `Preset ${address}`, kind, number, content: staticContent(), ...(mode && mode !== 'selective' ? { mode } : {}) };
}

// ------------------------------------------------------------------ plan ----

export interface Context {
  show: Show;
  selection: FixtureId[];
  page: number;
  /** Executor the operator selected on screen (target for Store Cue / Go). */
  selectedExecutor: number | null;
  /** MA3 selected sequence (target for Store Cue, Goto Cue …); ui resolves its fallbacks. */
  selectedSequence?: number | null;
  /** Preset kind for Store Preset when no /option says otherwise. */
  presetKind: PresetKind;
  /** Programmer modes now on, for the toggling keywords. */
  modes?: { blind?: boolean; highlight?: boolean; freeze?: boolean; preview?: boolean };
  /** Cue being edited in Blind (Edit Cue), if any. */
  editing?: { sequence: number; number: number } | null;
  /** The programmer's MAtricks, for Align. */
  matricks?: Matricks;
  /** MA3 Step held: each preset goes into its own step. */
  stepped?: boolean;
  /** Store settings (MA3 Store Settings pop-up): what Store does without options. */
  storeDefaults?: StoreDefaults;
  /** What the Store options pop-up was answered with per one-cue sequence (MA3 remembers it): no second ask. */
  oneCueChoice?: Record<number, 'merge' | 'overwrite' | 'remove'>;
  /** Views, macros and layouts as the screen has them (kept in the ui map, not the show), for taken slots and names. */
  pools?: UiPools;
  /** Sequences playing now, so Delete can ask before it changes the stage output. */
  running?: number[];
}

export type Shield = 'off' | 'up_from_zero' | 'above_zero';
/** MA3 Store Settings: If not empty, Cue Only, Shield tracked values, Preset Mode, plus Pult's Skip tracked values. */
export interface StoreDefaults {
  /** MA3 Data Source: the programmer, or what the lamps show now. Missing = programmer. */
  source?: 'programmer' | 'output';
  ifNotEmpty: 'ask' | 'merge' | 'overwrite' | 'remove' | 'release';
  cueOnly: boolean;
  shield: Shield;
  skipTracked: boolean;
  /** MA3 MAtricks: a preset keeps the MAtricks it was made with. Missing = on. */
  matricks?: boolean;
  /** MA3 Embedded: values from called presets stay linked to them. Missing = on. */
  embedded?: boolean;
  /** MA3 Preset Mode: the mode a preset Store uses without /selective, /global or /universal. */
  presetMode?: PresetScope;
}

/** What a preset Store leaves out, for store_preset. */
export const presetKeep = (d?: StoreDefaults) => ({ ...(d?.matricks === false ? { matricks: false } : {}), ...(d?.embedded === false ? { embedded: false } : {}) });

/** Store into something that exists without an option: the Store options pop-up asks. */
export type StoreAsk =
  /** second: Store on an executor / sequence whose sequence holds one cue (MA3 offers Create Second Cue). */
  | { kind: 'cue'; sequence: number; number: number; name?: string; cueOnly?: boolean; skipTracked?: boolean; filter?: PresetKind[]; second?: boolean }
  | { kind: 'preset'; preset: PresetRef; name?: string; scope?: PresetScope };
export type PresetScope = 'selective' | 'global' | 'universal';
const SCOPES: PresetScope[] = ['selective', 'global', 'universal'];
const STORE_MODES = ['merge', 'overwrite', 'remove', 'create'];
/** MA3 /CreateSecondCue (/C): store the next whole cue into a sequence that holds one cue. */
const SECOND_CUE = ['createsecondcue', 'c'];

export interface Plan {
  commands: Command[];
  /** UI-only effects, such as selecting an executor. */
  selectExecutor?: number;
  /** Select Sequence n: the selected sequence, with or without an executor. */
  selectSequence?: number;
  /** Edit Executor: open its settings pop-up. */
  editExecutor?: number;
  /** Edit Sequence n: open its sequence settings pop-up (MA3 Settings). */
  editSequence?: number;
  /** A view command, carried out by the screen, not the engine. */
  view?: ViewAction;
  /** Appearance pool actions the UI carries out (editor, ui-map objects). */
  appearance?: AppearanceAction;
  /** Delete Appearance: ui-map objects that used these lose them. */
  lookGone?: number[];
  /** Edit on an empty slot: `commands` make the empty object, then its editor opens. */
  created?: boolean;
  /** Edit on a preset without a phaser: open its settings pop-up (preset id). */
  editPreset?: number;
  /** Open this preset's phaser in the phaser editor (preset id). */
  editPhaser?: number;
  /** Stage a patch change in the Patch draft (Fixture 301 Patch 1.15). */
  patch?: { fixtures: number[]; address: { universe: number; address: number } | null };
  /** A pool command the screen carries out (see pools.ts): Store / Call / Edit of
   * screen pools, and Copy / Move / Delete / Label of views, macros, layouts. */
  pool?: PoolAction;
  /** A Move renumbered pool objects: references in the ui map follow. */
  follow?: Follow;
  /** Assign Group 1 At Layout 2: the object becomes a layout element. */
  layout?: LayoutAction;
  /** Ask with the Store options pop-up instead of storing. */
  storeAsk?: StoreAsk;
  /** Copy / Move onto an occupied slot: ask which option to run it with (MA3 pop-up). */
  copyAsk?: CopyAsk;
  /** Delete of sequences that are on executors or running: ask first (MA3 asks before Delete changes the stage output). */
  deleteAsk?: DeleteAsk;
  /** Edit Cue: load the cue into the programmer and work in Blind. */
  editCue?: { sequence: number; number: number };
  /** MA3 Help: open the manual (with a search for the rest of the line). */
  help?: { query: string };
}

export type LayoutAction =
  | { op: 'assign'; id: number; obj: { kind: 'group' | 'preset' | 'sequence' | 'macro' | 'view'; id: number | string } }
  /** Copy / Move Layout 1.3 Thru 1.8 At Layout 2: elements into another layout. */
  | { op: 'copyElements'; move: boolean; from: { layout: number; e: number[] }[]; to: number };

/** Copy or Move onto a slot that holds something: the pop-up re-runs the
 * line with one of these options. */
export interface CopyAsk { target: string; options: CopyOption[] }

/** A sequence Delete would take off executors or stop: the pop-up lists them,
 * Delete re-runs the line with /force. */
export interface DeleteAsk { sequences: { id: number; name: string; executors: string[]; running: boolean }[] }

/** Options that skip the Delete pop-up: Pult's /force and MA3's /NoConfirmation (/nc, /n). */
const NO_CONFIRM = ['force', 'noconfirmation', 'nc', 'n'];
const COPY_OPTIONS: CopyOption[] = ['merge', 'overwrite', 'swap'];

/** Appearances: open the editor, label, or set the look of ui-map objects
 * (macros, views, layouts; engine objects go through set_appearance). */
export type AppearanceAction =
  | { op: 'assign'; look: number | null; ui: { kind: 'macro' | 'view' | 'layout'; ids: number[] }[]; elements?: { layout: number; e: number[] }[] };


/** Executor 3 (on the current page, where a fixed executor covers its slot) or Executor 2.3. */
export function findExecutor(ctx: Context, ref: string): Executor | undefined {
  const [a, b] = ref.split('.');
  const page = b ? parseInt(a) : ctx.page;
  const slot = parseInt(b ?? a);
  return visibleExecutor(ctx.show, page, slot) ?? undefined;
}

/** A page by number or by name (`Page "Band"`). */
function pageOf(ctx: Context, o: ObjRef | undefined, label?: string): number {
  if (o && !o.spans.length && label !== undefined) {
    const hit = ctx.show.pages?.find((x) => x.name.toLowerCase() === label.toLowerCase());
    if (!hit) throw new Error(`no page called "${label}"`);
    return hit.number;
  }
  const n = single(o);
  if (!Number.isInteger(n) || n < 1 || n > MAX_PAGE) throw new Error(`page must be 1-${MAX_PAGE}`);
  return n;
}

function execRef(ctx: Context, ref: string): { page: number; slot: number } {
  const [a, b] = ref.split('.');
  return { page: b ? parseInt(a) : ctx.page, slot: parseInt(b ?? a) };
}

/** Executors exist only on surfaces (Menu > Surfaces); a show without surfaces takes any. */
function onSurface(ctx: Context, slot: number) {
  if (!readControllers(ctx.show).length || allSlots(ctx.show).has(slot)) return;
  throw new Error(`executor ${slot} is on no surface (Menu, Surfaces)`);
}

function execSequence(ctx: Context, e: Executor | undefined): number | null {
  return e && typeof e.assignment === 'object' && 'sequence' in e.assignment ? e.assignment.sequence : null;
}

/** The sequence a cue command means: explicit Sequence/Executor, else the selected executor's. */
function cueSequence(ctx: Context, p: Parsed): number {
  const s = p.objects.find((o) => o.kind === 'sequence');
  if (s) return single(s);
  const ex = p.objects.find((o) => o.kind === 'executor');
  if (ex) {
    const id = execSequence(ctx, findExecutor(ctx, ex.spans[0].from));
    if (id == null) throw new Error(`executor ${ex.spans[0].from} has no sequence`);
    return id;
  }
  // MA3: the selected sequence. Without one, the selected executor's, else executor 1.1's.
  if (ctx.selectedSequence != null) return ctx.selectedSequence;
  const sel = ctx.show.executors.find((e) => e.id === ctx.selectedExecutor)
    ?? ctx.show.executors.find((e) => e.page === 1 && e.slot === 1);
  const id = execSequence(ctx, sel);
  if (id == null) throw new Error('select a sequence first, or add Sequence <n>');
  return id;
}

const PRESET_KINDS: PresetKind[] = ['dimmer', 'position', 'gobo', 'color', 'beam', 'focus', 'control', 'all'];

/**
 * A bare preset number means that number in the current feature group's
 * pool, as tapping a tile in the dynamic preset pool does: with Color up,
 * Preset 3 is Preset 4.3. Without this a bare number was the engine's
 * internal id, so Store Preset 5 could make a second 4.5.
 */
/** Ids of the stored presets an object names (`Preset 4.1 Thru 4.6`; `Thru 6` stays in the pool). */
function presetsIn(o: ObjRef, ctx: Context): number[] {
  const split = (t: string, pool: string) => (t.includes('.') ? t.split('.') : [pool, t]).map(Number);
  const dyn = String(poolRef(1, ctx.presetKind)).split('.')[0];
  const ids: number[] = [];
  for (const s of o.spans) {
    const [pool, a] = split(s.from, dyn), [to, b] = s.to ? split(s.to, String(pool)) : [pool, a];
    if (to !== pool) throw new Error('give presets of one pool, such as Preset 4.1 Thru 4.6');
    const hit = ctx.show.presets.filter((x) => {
      const [k, n] = presetAddress(x).split('.').map(Number);
      return k === pool && n >= Math.min(a, b) && n <= Math.max(a, b);
    });
    if (!hit.length) throw new Error(`no preset ${pool}.${a}`);
    ids.push(...hit.map((x) => x.id));
  }
  return ids;
}

export function poolRef(ref: PresetRef, kind: PresetKind): PresetRef {
  if (typeof ref === 'string') return ref;
  const pool = PRESET_POOLS.find((p) => p.kind === kind)?.pool ?? 21;
  return `${pool}.${ref}`;
}

/** MA3: labelling several objects with a name that ends in a number counts
 * up ("Spot 1" → Spot 1, Spot 2 …); without a number they all get the name. */
export function numberedNames(name: string, n: number): string[] {
  const m = n > 1 ? /^(.*?)(\d+)$/.exec(name) : null;
  if (!m) return Array(n).fill(name);
  const start = parseInt(m[2]);
  return Array.from({ length: n }, (_, i) => `${m[1]}${start + i}`);
}

/** The name an object has now ("Group 3", "Executor 1.101" → its sequence),
 * for the Label pop-up; undefined where Pult can't tell. */
export function currentName(ctx: Context, words: string): string | undefined {
  try {
    const parsed = parse(words);
    const o = parsed.objects.find((x) => x.kind === 'cue') ?? parsed.objects[0];
    if (!o || o.spans.length !== 1) return undefined;
    const s = ctx.show;
    switch (o.kind) {
      case 'group': return s.groups.find((x) => x.id === single(o))?.name;
      case 'sequence': return s.sequences.find((x) => x.id === single(o))?.name;
      case 'executor': {
        const id = execSequence(ctx, findExecutor(ctx, o.spans[0].from));
        return s.sequences.find((x) => x.id === id)?.name;
      }
      case 'preset': {
        const ref = poolRef(presetRef(o), ctx.presetKind);
        return s.presets.find((x) => presetAddress(x) === ref)?.name;
      }
      case 'fixture': return s.fixtures.find((x) => x.id === single(o))?.name;
      case 'cue': {
        const seq = s.sequences.find((x) => x.id === cueSequence(ctx, parsed));
        return seq?.cues.find((c) => c.number === single(o))?.name;
      }
      case 'page': return s.pages?.find((x) => x.number === single(o))?.name;
      // Every other pool (shapes, MAtricks, appearances, views, macros, layouts).
      default: return isPool(o.kind) ? poolItems(o.kind, s, ctx.pools)?.find((x) => x.id === single(o))?.name : undefined;
    }
  } catch { return undefined; }
}

/**
 * Copy / Move cues (MA3 Copy Cue): one cue, Thru ranges (open Thru = to the
 * last cue), + lists, in the same sequence or At Sequence n [Cue m] (no cue
 * number = the same numbers). Cues listed in rising order keep their
 * spacing from the first cue; reversed ranges and lists out of order land
 * on whole steps. When the spaced cues would reach the next existing cue,
 * the spacing shrinks by tens until they fit before it (MA3: Copy Cue 1
 * Thru 4 At 11 with cue 12 there gives 11, 11.1, 11.3). Only the first
 * target can then be a taken cue: Copy asks /Merge or /Overwrite. One
 * edit_batch = one Oops step.
 */
function planCueCopy(p: Parsed, ctx: Context, first: ObjRef, opt: CopyOption | undefined,
  ask: (target: string, options: CopyOption[]) => Plan): Plan {
  const Verb = p.verb === 'copy' ? 'Copy' : 'Move';
  const sequence = cueSequence(ctx, p);
  const seq = ctx.show.sequences.find((q) => q.id === sequence);
  if (!seq) throw new Error(`no sequence ${sequence}`);
  const toSeqId = p.atSequence ? single(p.atSequence)
    : p.atObject?.kind === 'sequence' ? single(p.atObject) : sequence;
  const toSeq = ctx.show.sequences.find((q) => q.id === toSeqId);
  if (!toSeq) throw new Error(`no sequence ${toSeqId}`);
  const other = toSeqId !== sequence;
  const r3 = (n: number) => Math.round(n * 1000) / 1000;
  const range = first.spans.length > 1 || first.spans[0]?.to !== undefined;
  const nums = range ? cueNumbers(first, seq) : [single(first)];
  if (!nums.length) throw new Error('no cues in that range');
  for (const n of nums) if (!seq.cues.some((c) => c.number === n)) throw new Error(`no cue ${n} in sequence ${sequence}`);
  const toTyped = p.at && 'level' in p.at ? p.at.level : p.atObject?.kind === 'cue' ? single(p.atObject) : undefined;
  if (toTyped === undefined && !other) throw new Error(`${Verb} Cue <n> At <n>, or At Sequence <n> Cue <n>`);
  const seqArgs = other ? { to_sequence: toSeqId } : {};

  // Same sequence, Move: renumber (ranges keep their spacing, as before).
  if (p.verb === 'move' && !other) {
    const to = toTyped!;
    if (!range) return { commands: [{ cmd: 'edit', op: 'renumber_cue', sequence, number: nums[0], to }] };
    const sorted = [...nums].sort((a, b) => a - b);
    const d = to - sorted[0];
    if (d === 0) return { commands: [] };
    const r = (n: number) => r3(n + d);
    const moving = new Set(sorted);
    const clash = seq.cues.find((c) => !moving.has(c.number) && sorted.some((n) => r(n) === c.number));
    if (clash) throw new Error(`cue ${clash.number} is in the way; move it first`);
    if (r(sorted[0]) <= 0) throw new Error('cue numbers start above 0');
    // Moving up: the last cue first, so no cue lands on one still to move.
    const order = d > 0 ? [...sorted].reverse() : sorted;
    return { commands: [{ cmd: 'edit_batch', edits: order.map((n) => ({ op: 'renumber_cue', sequence, number: n, to: r(n) })) }] };
  }

  // Target numbers. At Sequence n without a cue: the same numbers.
  let targets: number[];
  if (toTyped === undefined) targets = [...nums];
  else {
    const rising = nums.every((n, i) => i === 0 || n > nums[i - 1])
      && first.spans.every((s) => s.to === undefined || s.to === 'Infinity' || parseFloat(s.to) >= parseFloat(s.from));
    const offs = nums.map((n, i) => (rising ? n - nums[0] : i));
    const start = toTyped;
    // Cues being copied out of the way do not block (same sequence only).
    const blockers = toSeq.cues.map((c) => c.number).filter((n) => n > start);
    const next = blockers.length ? Math.min(...blockers) : Infinity;
    let k = 1;
    const span = Math.max(...offs);
    while (start + span * k >= next) {
      k /= 10;
      if (k < 0.001) throw new Error(`the cues do not fit between cue ${start} and cue ${next}`);
    }
    targets = offs.map((o) => r3(start + o * k));
    // No two cues on one number after rounding.
    if (new Set(targets).size !== targets.length) throw new Error(`the cues do not fit between cue ${start} and cue ${next}`);
  }
  if (targets[0] <= 0) throw new Error('cue numbers start above 0');
  const taken = (n: number) => toSeq.cues.some((c) => c.number === n);
  const pairs = nums.map((n, i) => [n, targets[i]] as const).filter(([n, t]) => other || n !== t);
  if (!pairs.length) return { commands: [] };
  const hit = pairs.filter(([, t]) => taken(t));
  if (p.verb === 'move') {
    // Move to another sequence (MA3 Cut + Paste): copy, then delete here.
    if (hit.length) throw new Error(`cue ${hit[0][1]} in sequence ${toSeqId} is taken; move it first`);
    return { commands: [{ cmd: 'edit_batch', edits: [
      ...pairs.map(([n, t]) => ({ op: 'copy_cue', sequence, number: n, to: t, ...seqArgs })),
      ...pairs.map(([n]) => ({ op: 'delete_cue', sequence, number: n })),
    ] }] };
  }
  const where = other ? `Sequence ${toSeqId} Cue` : 'Cue';
  if (hit.length && opt !== 'merge' && opt !== 'overwrite') return ask(`${where} ${hit.map(([, t]) => t).join(', ')}`, ['merge', 'overwrite']);
  const edit = ([n, t]: readonly [number, number]) => ({ op: 'copy_cue', sequence, number: n, to: t, ...seqArgs, ...(taken(t) ? { mode: opt } : {}) });
  // New cues first, cues onto taken cues last: a source cue is copied
  // before anything merges into it.
  const ordered = [...pairs.filter(([, t]) => !taken(t)), ...pairs.filter(([, t]) => taken(t))];
  if (ordered.length === 1) return { commands: [{ cmd: 'edit', ...edit(ordered[0]) }] };
  return { commands: [{ cmd: 'edit_batch', edits: ordered.map(edit) }] };
}

/**
 * Copy / Move of several pool objects (MA3 Thru, open Thru, + and - lists).
 * They land from the target on and keep their spacing. Move shifts what is
 * in the way on; Copy onto taken slots asks Merge / Overwrite once for all.
 * One edit batch, so one Oops; references follow each single move.
 */
function planPoolMany(p: Parsed, ctx: Context, first: ObjRef, opt: CopyOption | undefined, ask: (target: string, options: CopyOption[]) => Plan): Plan {
  const k = first.kind as PoolKind, def = POOLS[k];
  const Verb = p.verb === 'copy' ? 'Copy' : 'Move', moving = p.verb === 'move';
  const askTaken = (taken: string[]) => ask(taken.length > 3 ? `${taken.slice(0, 3).join(', ')} …` : taken.join(', '), def.copyOver);
  if (k === 'preset') {
    const addr0 = String(poolRef(first.spans[0].from.includes('.') ? first.spans[0].from : parseInt(first.spans[0].from), ctx.presetKind));
    const pool = addr0.split('.')[0];
    const part = (x: string) => {
      if (!x.includes('.')) return x;
      const [a, b] = x.split('.');
      if (a !== pool) throw new Error(`${Verb} takes presets of one pool, such as Preset ${pool}.1 Thru ${pool}.5`);
      return b;
    };
    const inPool = ctx.show.presets.filter((x) => presetAddress(x).split('.')[0] === pool);
    const numOf = (x: Preset) => Number(presetAddress(x).split('.')[1]);
    const idAt = new Map(inPool.map((x) => [numOf(x), x.id]));
    const srcs = expandSlots(first.spans.map((s) => ({ ...s, from: part(s.from), to: s.to === undefined ? undefined : part(s.to) })), [...idAt.keys()], 'Preset', (n) => `Preset ${pool}.${n}`);
    let to: number | undefined;
    const tRaw = p.at && 'preset' in p.at ? String(poolRef(p.at.preset, ctx.presetKind)) : p.at && 'level' in p.at ? (p.at.raw ?? String(p.at.level)) : undefined;
    if (tRaw !== undefined) {
      if (tRaw.includes('.') && tRaw.split('.')[0] !== pool) throw new Error(`a preset stays in its pool: ${Verb} … At ${pool}.<n>`);
      to = Number(tRaw.includes('.') ? tRaw.split('.')[1] : tRaw);
    }
    if (to === undefined || !Number.isInteger(to) || to < 1) throw new Error(`${Verb} Preset ${pool}.1 Thru ${pool}.5 At <n>`);
    const addr = (n: number) => `${pool}.${n}`;
    if (moving) {
      const moves = multiMoves(idAt.keys(), srcs, to);
      if (!moves.length) throw new Error('the presets are there already');
      const at = new Map(idAt);
      const edits = moves.map(([a, b]) => { const id = at.get(a)!; at.delete(a); at.set(b, id); return { op: 'move_pool_item', pool: 'preset', from: id, to: b }; });
      return { commands: [{ cmd: 'edit_batch', edits }], follow: { kind: 'preset', moves: netMoves(moves).map(([a, b]): [string, string] => [addr(a), addr(b)]) } };
    }
    const pairs = copyPairs(srcs, to);
    const taken = pairs.filter(([, b]) => idAt.has(b));
    if (taken.length && (!opt || !def.copyOver.includes(opt))) return askTaken(taken.map(([, b]) => `Preset ${addr(b)}`));
    const edits = pairs.map(([a, b]) => ({ op: 'copy_pool_item', pool: 'preset', from: idAt.get(a)!, to: b, ...(idAt.has(b) ? { mode: opt } : {}) }));
    return { commands: [{ cmd: 'edit_batch', edits }] };
  }
  const to = p.atObject?.kind === k ? single(p.atObject) : p.at && 'level' in p.at ? p.at.level : undefined;
  if (to === undefined || !Number.isInteger(to) || to < 1) throw new Error(`${Verb} ${def.word} 1 Thru 4 At <n>`);
  const items = poolItems(k, ctx.show, ctx.pools);
  if (def.home === 'ui') {
    // Views, macros, layouts: the screen moves them; it checks there when it has no list here.
    const used = items?.map((x) => x.id);
    const ids = used ? expandSlots(first.spans, used, def.word) : first.spans.filter((s) => s.sign === 1 && s.to === undefined).map((s) => Number(s.from));
    if (!ids.length) throw new Error(`${Verb} ${def.word} 1 Thru 4 At <n>`);
    if (!moving && used && opt !== 'overwrite') {
      const taken = copyPairs(ids, to).filter(([, b]) => used.includes(b));
      if (taken.length) return askTaken(taken.map(([, b]) => `${def.word} ${b}`));
    }
    return { commands: [], pool: { kind: k, op: moving ? 'move' : 'copy', id: ids[0], to, ids, ...(opt === 'overwrite' ? { overwrite: true } : {}) } };
  }
  const used = items!.map((x) => x.id);
  const srcs = expandSlots(first.spans, used, def.word);
  if (moving) {
    const moves = multiMoves(used, srcs, to);
    if (!moves.length) throw new Error(`the ${def.word.toLowerCase()}s are there already`);
    return { commands: [{ cmd: 'edit_batch', edits: moves.map(([a, b]) => ({ op: 'move_pool_item', pool: k, from: a, to: b })) }],
      follow: { kind: k, moves: netMoves(moves).map(([a, b]): [string, string] => [String(a), String(b)]) } };
  }
  const pairs = copyPairs(srcs, to);
  const taken = pairs.filter(([, b]) => used.includes(b));
  if (taken.length && (!opt || !def.copyOver.includes(opt))) return askTaken(taken.map(([, b]) => `${def.word} ${b}`));
  return { commands: [{ cmd: 'edit_batch', edits: pairs.map(([a, b]) => ({ op: 'copy_pool_item', pool: k, from: a, to: b, ...(used.includes(b) ? { mode: opt } : {}) })) }] };
}

/** Cue numbers an object names, read against the sequence's cues (Thru takes every cue in between). */
function cueNumbers(o: ObjRef, seq: Sequence | undefined): number[] {
  const out: number[] = [];
  for (const s of o.spans) {
    if (s.from === 'off') continue;
    const a = parseFloat(s.from), b = s.to !== undefined ? parseFloat(s.to) : a;
    const lo = Math.min(a, b), hi = Math.max(a, b);
    const hit = s.to !== undefined ? (seq?.cues ?? []).map((c) => c.number).filter((n) => n >= lo && n <= hi) : [a];
    for (const n of hit) {
      const k = out.indexOf(n);
      if (s.sign === 1 && k < 0) out.push(n);
      if (s.sign === -1 && k >= 0) out.splice(k, 1);
    }
  }
  return out;
}

/** Every attribute the show's fixture types have. */
export function showAttributes(show: Show): string[] {
  const out = new Set<string>();
  for (const t of show.fixture_types) for (const m of t.modes) for (const c of m.channels) out.add(c.attribute);
  return [...out];
}

/** `Attribute "pan"` → "Pan": matched to the show's attributes, any case. */
export function findAttribute(show: Show, name: string): string {
  const all = showAttributes(show);
  const hit = all.find((a) => a === name) ?? all.find((a) => a.toLowerCase() === name.toLowerCase());
  if (!hit) throw new Error(`no attribute "${name}" in this show`);
  return hit;
}

const ALIGN_ORDER: Align[] = ['off', 'fan', 'rise', 'fall', 'edges', 'centre'];
const ALIGN_SYM: Record<string, Align> = { off: 'off', '/': 'fan', '<': 'rise', '>': 'fall', '><': 'edges', '<>': 'centre' };

/** Fixture ids an object names (groups flattened), for If. */
function objectFixtures(ctx: Context, o: ObjRef): FixtureId[] {
  if (o.kind === 'fixture') return expandFixtures(o, ctx.show);
  if (o.kind === 'group') {
    const out: FixtureId[] = [];
    for (const g of expand(o)) {
      const grp = ctx.show.groups.find((x) => x.id === g);
      if (!grp) throw new Error(`no group ${g}`);
      for (const f of grp.fixtures) if (!out.some((x) => String(x) === String(f))) out.push(f);
    }
    return out;
  }
  throw new Error(`${o.kind} here: give a group or fixtures`);
}

/** MA3 Appearance commands. `Assign Appearance 0 At …` takes the look off (Pult). */
function planAppearance(p: Parsed, ctx: Context): Plan | null {
  const first = p.objects[0];
  if (first?.kind !== 'appearance') return null;
  const has = (id: number) => ctx.show.appearances?.some((a) => a.id === id);
  switch (p.verb) {
    case 'assign': {
      const look = single(first);
      if (look !== 0 && !has(look)) throw new Error(`no appearance ${look}`);
      const targets: Record<string, unknown>[] = [];
      const uiT: { kind: 'macro' | 'view' | 'layout'; ids: number[] }[] = [];
      const els: { layout: number; e: number[] }[] = [];
      const objs = [...p.objects.slice(1), ...(p.atObject ? [p.atObject] : [])];
      if (!objs.length) throw new Error('Assign Appearance <n> At <object>');
      for (const o of objs) {
        switch (o.kind) {
          case 'group': case 'sequence': case 'matricks': for (const id of expand(o)) targets.push({ kind: o.kind, id }); break;
          case 'page': for (const page of expand(o)) targets.push({ kind: 'page', page }); break;
          case 'preset': {
            const ref = poolRef(presetRef(o), ctx.presetKind);
            const hit = ctx.show.presets.find((x) => presetAddress(x) === ref);
            if (!hit) throw new Error(`no preset ${ref}`);
            targets.push({ kind: 'preset', id: hit.id });
            break;
          }
          case 'cue': {
            const sequence = cueSequence(ctx, p);
            const seq = ctx.show.sequences.find((s) => s.id === sequence);
            for (const number of cueNumbers(o, seq)) targets.push({ kind: 'cue', sequence, number });
            break;
          }
          // MA3: an executor shows its sequence's appearance.
          case 'executor': {
            const id = execSequence(ctx, findExecutor(ctx, o.spans[0].from));
            if (id == null) throw new Error(`executor ${o.spans[0].from} holds no sequence`);
            targets.push({ kind: 'sequence', id });
            break;
          }
          // MA3 element address: Layout 1.5 = element 5 of layout 1 (Thru within one layout).
          case 'layout':
            if (o.spans.some((s) => s.from.includes('.'))) { for (const s of o.spans) els.push(layoutElements(s.from, s.to)); break; }
            uiT.push({ kind: o.kind, ids: expand(o) }); break;
          case 'macro': case 'view': uiT.push({ kind: o.kind, ids: expand(o) }); break;
          default: throw new Error(`a ${o.kind} can't take an appearance`);
        }
      }
      return { commands: targets.length ? [{ cmd: 'edit', op: 'set_appearance', targets, appearance: look || null }] : [], appearance: { op: 'assign', look: look || null, ui: uiT, ...(els.length ? { elements: els } : {}) } };
    }
    // Store / Call / Edit / Copy / Move / Delete / Label: like every pool.
    default: return null;
  }
}

/** Lowest sequence number not in use, from 1 (MA3 fills gaps). */
export const firstFreeSequence = (seqs: { id: number }[]) => { const used = new Set(seqs.map((s) => s.id)); let n = 1; while (used.has(n)) n++; return n; };

export function plan(p: Parsed, ctx: Context): Plan {
  const look = planAppearance(p, ctx);
  if (look) return look;
  // MA3 "Sequence 2 Cue 3" names a cue of that sequence, the same as
  // "Cue 3 Sequence 2" (the Sequence sheet's tap sends it this way). Without this,
  // Delete Sequence 2 Cue 3 deleted the whole sequence. Label reads it at parse.
  if (p.verb !== 'label' && p.objects[0]?.kind === 'sequence' && p.objects[1]?.kind === 'cue')
    p = { ...p, objects: [p.objects[1], p.objects[0], ...p.objects.slice(2)] };
  const cmds: Command[] = [];
  const first = p.objects[0];
  const obj = (k: ObjectKind) => p.objects.find((o) => o.kind === k);
  const attribute = p.attribute !== undefined ? findAttribute(ctx.show, p.attribute) : undefined;
  const at = () => {
    if (p.at) {
      if ('release' in p.at) cmds.push({ cmd: 'release', attributes: attribute ? [attribute] : [] });
      else if ('default' in p.at) cmds.push({ cmd: 'at_default', attributes: attribute ? [attribute] : [] });
      else if ('preset' in p.at) cmds.push({ cmd: ctx.stepped ? 'apply_preset_stepped' : 'apply_preset', preset: poolRef(p.at.preset, ctx.presetKind) });
      else if (p.at.to !== undefined) cmds.push({ cmd: 'fan_attribute', attribute: attribute ?? 'Dimmer', from: clamp01(p.at.level / 100), to: clamp01(p.at.to / 100) });
      else cmds.push({ cmd: 'set_attribute', attribute: attribute ?? 'Dimmer', value: clamp01(p.at.level / 100) });
    } else if (attribute !== undefined && !p.verb) throw new Error(`Attribute "${attribute}" At <level>`);
    for (const [key, tm] of [['fade', p.fade], ['delay', p.delay]] as const) {
      if (!tm) continue;
      cmds.push({ cmd: 'programmer_timing', ...(key === 'delay' ? { delay: true } : {}), ...(tm.from !== undefined ? { from: tm.from } : {}), ...(tm.to !== undefined ? { to: tm.to } : {}) });
    }
    if (p.phase) {
      const ph = p.phase;
      cmds.push({ cmd: 'phaser_phase', op: ph.reset ? 'reset' : { spread: { from: ph.from ?? 0, to: ph.to ?? ph.from ?? 0 } } });
    }
  };
  // If: fixtures outside this object drop out.
  const ifSet = p.ifObject ? new Set(objectFixtures(ctx, p.ifObject).map(String)) : null;

  // MA3 CueFade / CueDelay on cues of the selected sequence.
  if (p.cueFade || p.cueDelay) {
    const cueObj = obj('cue');
    if (!cueObj) throw new Error('Cue timing needs a cue: Cue 3 CueFade 0/5');
    const sequence = cueSequence(ctx, p);
    if (cueObj.spans.some((x) => x.from === 'off')) {
      // The OffCue's fade is the sequence's off fade (one time: in or out, whichever was typed).
      const tm = p.cueFade;
      const t = tm?.out ?? tm?.in;
      if (t === undefined) throw new Error('The off cue has a fade only: Sequence 1 Cue "OffCue" CueFade 3');
      return { commands: [{ cmd: 'edit', op: 'update_sequence', id: sequence, off_fade: t } as Command] };
    }
    const seq = ctx.show.sequences.find((s) => s.id === sequence);
    const numbers = cueNumbers(cueObj, seq).filter((n) => seq?.cues.some((c) => c.number === n));
    if (!numbers.length) throw new Error(`no such cue in sequence ${sequence}`);
    const t: Record<string, number | null> = {};
    for (const [tm, a, b] of [[p.cueFade, 'fade', 'out_fade'], [p.cueDelay, 'delay', 'out_delay']] as const) {
      if (!tm) continue;
      if (tm.in !== undefined) t[a] = tm.in;
      if (tm.out !== undefined) t[b] = tm.out;
    }
    return { commands: numbers.map((number) => ({ cmd: 'edit', op: 'update_cue', sequence, number, ...t })) };
  }

  if (p.phaserStep) {
    const ps = p.phaserStep;
    if (p.verb === 'delete') {
      if (!('goto' in ps)) throw new Error('Delete Step needs a step number, such as Delete Step 2');
      return { commands: [{ cmd: 'phaser_step', move: { goto: ps.goto } }, { cmd: 'step_edit', op: 'delete' }] };
    }
    if (p.verb) throw new Error('Step goes with Next, Prev, a number, All or Delete');
    // A selection typed before it still selects ("Group 2 Step 2").
    const sel = p.objects.length ? plan({ ...p, phaserStep: undefined }, ctx).commands : [];
    return { commands: [...sel, { cmd: 'phaser_step', move: 'goto' in ps ? { goto: ps.goto } : ps.move }] };
  }
  if (p.help !== undefined) return { commands: [], help: { query: p.help } };
  if (p.output !== undefined) return { commands: [{ cmd: 'output', on: p.output }] };
  if (p.grid) {
    const g = p.grid;
    if (g.down) return { commands: [{ cmd: 'select_down' }] };
    if (g.up) return { commands: [{ cmd: 'select_up' }] };
    if (g.store) return { commands: [{ cmd: 'grid_store' }] };
    return { commands: [{ cmd: 'set_grid_cursor', ...g.at, ...(g.mode ? { mode: g.mode } : {}) }] };
  }
  switch (p.verb) {
    case 'clear': return { commands: [{ cmd: 'clear' }] };
    case 'oops': return { commands: [{ cmd: 'oops' }] };
    case 'edit': {
      if (first?.kind === 'page') {
        const page = pageOf(ctx, first, p.label);
        if (ctx.show.pages?.some((x) => x.number === page) || ctx.show.executors.some((x) => x.page === page)) throw new Error(`Page ${page} has no editor yet`);
        return { commands: emptyObject(ctx, 'page', page), created: true };
      }
      if (first && isPool(first.kind) && first.kind !== 'preset') {
        const kind = first.kind, id = poolId(first), def = POOLS[kind];
        // MA3: Edit on an empty slot makes the object, then opens its editor.
        // Views, macros and layouts are the screen's: it makes them (ui.svelte.ts verbs).
        const make = def.home === 'show' && !poolItems(kind, ctx.show)?.some((x) => x.id === id);
        if (!def.edit && !make) throw new Error(`${def.word} ${id} has no editor yet`);
        return {
          commands: make ? emptyObject(ctx, kind, id) : [],
          ...(make ? { created: true } : {}),
          ...(kind === 'sequence' ? { selectSequence: id, editSequence: id } : def.edit ? { pool: { kind, op: 'edit' as const, id } } : {}),
        };
      }
      if (first?.kind === 'executor') {
        const e = findExecutor(ctx, first.spans[0].from);
        if (!e) throw new Error(`executor ${first.spans[0].from} is empty`);
        return { commands: [], selectExecutor: e.id, editExecutor: e.id };
      }
      if (first?.kind === 'cue') {
        const sequence = cueSequence(ctx, p);
        const number = single(first);
        if (!ctx.show.sequences.find((s) => s.id === sequence)?.cues.some((c) => c.number === number)) throw new Error(`no cue ${number} in sequence ${sequence}`);
        return { commands: [], editCue: { sequence, number } };
      }
      if (first?.kind !== 'preset') throw new Error('Edit what? A cue, an executor or a pool object, such as Edit Cue 2 or Edit Macro 3');
      // MA3: phasers are stored in presets; Edit on one opens its phaser.
      const ref = poolRef(presetRef(first), ctx.presetKind);
      const hit = ctx.show.presets.find((x) => presetAddress(x) === ref);
      if (!hit) {
        const id = Math.max(0, ...ctx.show.presets.map((x) => x.id)) + 1;
        return { commands: [{ cmd: 'edit', op: 'put_preset', preset: emptyPreset(ctx, String(ref), id) }], created: true, editPreset: id };
      }
      return { commands: [], ...(presetPhaser(hit) ? { editPhaser: hit.id } : { editPreset: hit.id }) };
    }

    case 'store': {
      if (p.storeDefault) return { commands: [{ cmd: 'store_default', remove: p.options.includes('remove') }] };
      if (!first) throw new Error('Store what? Cue, Sequence, Group, Preset, Executor or View');
      // Pools the screen stores (View, Macro, Shape, Layout, MAtricks, Appearance): what each stores is in ui.svelte.ts.
      if (isPool(first.kind) && POOLS[first.kind].screen) return { commands: [], pool: { kind: first.kind, op: 'store', ...(first.spans.length ? { id: poolId(first) } : {}), ...(p.label !== undefined ? { name: p.label } : {}) } };
      // Store Page 3 "Encore": a page in the pool (with a name).
      if (first.kind === 'page') return { commands: [{ cmd: 'edit', op: 'label_page', page: pageOf(ctx, first), name: p.label ?? '' }] };
      const typedMode = p.options.find((o) => STORE_MODES.includes(o));
      const d = ctx.storeDefaults;
      // Typed options win; else the Store settings. In the ask they stay
      // as typed (undefined = the pop-up starts from the Store settings).
      const typedCueOnly = p.options.includes('cueonly') || undefined;
      const cueOnly = typedCueOnly ?? d?.cueOnly ?? false;
      // Store Cue 5 /skiptracked: values that already track in are left out
      // (dot2-style); /noskiptracked overrides a Store setting of On.
      const typedSkip = p.options.includes('skiptracked') ? true : p.options.includes('noskiptracked') ? false : undefined;
      const skipTracked = typedSkip ?? d?.skipTracked ?? false;
      const shield = d?.shield && d.shield !== 'off' ? { shield: d.shield } : {};
      const output = d?.source === 'output' ? { output: true } : {};
      const cueOpts = { ...output, ...(cueOnly ? { cue_only: true } : {}), ...(skipTracked ? { skip_tracked: true } : {}), ...shield };
      // Store Cue 5 /color /position: only those feature groups.
      const filter = p.options.filter((o) => o !== 'all' && (PRESET_KINDS as string[]).includes(o)) as PresetKind[];
      const f = filter.length ? { filter } : {};
      const mode = typedMode;
      // MA3: Store on an executor (or a sequence without a cue number) whose
      // sequence holds just one cue doesn't know what is meant, so it asks:
      // Create Second Cue, or Merge / Overwrite / Remove into that cue.
      // /CreateSecondCue (/C) or a typed mode answers; so does "If not empty".
      const second = p.options.some((o) => SECOND_CUE.includes(o));
      const oneCue = (sequence: number): Plan | null => {
        const cues = ctx.show.sequences.find((s) => s.id === sequence)?.cues ?? [];
        if (cues.length !== 1 || second) return null;
        const number = cues[0].number;
        const m = mode ?? ctx.oneCueChoice?.[sequence] ?? (d && d.ifNotEmpty !== 'ask' ? d.ifNotEmpty : undefined);
        if (m) return { commands: [{ cmd: 'store_cue', sequence, number, mode: m, ...cueOpts, ...(p.label ? { name: p.label } : {}), ...f }] };
        return { commands: [], storeAsk: { kind: 'cue', sequence, number, second: true, ...(p.label ? { name: p.label } : {}), ...(typedCueOnly ? { cueOnly: true } : {}), ...(typedSkip !== undefined ? { skipTracked: typedSkip } : {}), ...f } };
      };
      switch (first.kind) {
        case 'cue': case 'sequence': {
          // Store Cue 5, Store Cue 5 Sequence 2, Store Sequence 2 Cue 5;
          // without a cue number the engine stores the next whole cue.
          // While editing a cue in Blind, a bare Store Cue means that cue.
          const cue = obj('cue');
          const editing = ctx.editing && !cue?.spans.length && !obj('sequence') ? ctx.editing : null;
          const sequence = editing ? editing.sequence : cueSequence(ctx, p);
          const number = editing ? editing.number : cue?.spans.length ? single(cue) : undefined;
          if (number === undefined) { const one = oneCue(sequence); if (one) return one; }
          const exists = number !== undefined && !!ctx.show.sequences.find((s) => s.id === sequence)?.cues.some((c) => c.number === number);
          // Store settings "If not empty" answers instead of the pop-up.
          const m = mode ?? (exists && d && d.ifNotEmpty !== 'ask' ? d.ifNotEmpty : undefined);
          if (exists && !m) return { commands: [], storeAsk: { kind: 'cue', sequence, number: number!, ...(p.label ? { name: p.label } : {}), ...(typedCueOnly ? { cueOnly: true } : {}), ...(typedSkip !== undefined ? { skipTracked: typedSkip } : {}), ...f } };
          return { commands: [{ cmd: 'store_cue', sequence, ...(number !== undefined ? { number } : {}), ...(m ? { mode: m } : {}), ...cueOpts, ...(p.label ? { name: p.label } : {}), ...f }] };
        }
        case 'executor': {
          const ref = first.spans[0].from;
          const e = findExecutor(ctx, ref);
          const seq = execSequence(ctx, e);
          if (e && seq == null) throw new Error(`executor ${ref} holds no sequence`);
          if (seq != null) return oneCue(seq) ?? { commands: [{ cmd: 'store_cue', sequence: seq, ...(mode ? { mode } : {}), ...cueOpts, ...(p.label ? { name: p.label } : {}), ...f }] };
          // Empty slot: a new sequence on the lowest free number (MA3 fills gaps), then put it on the executor.
          const id = firstFreeSequence(ctx.show.sequences);
          const { page, slot } = execRef(ctx, ref);
          onSurface(ctx, slot);
          return { commands: [
            { cmd: 'store_cue', sequence: id, ...output, ...(p.label ? { name: p.label } : {}) },
            { cmd: 'edit', op: 'assign', page, slot, assignment: { sequence: id }, fader: 'master' },
          ] };
        }
        case 'group':
          return { commands: [{ cmd: 'store_group', group: single(first), ...(p.label ? { name: p.label } : {}) }] };
        case 'preset': {
          // An address names its pool; a bare number is in the pool of
          // /color, /position … or else of the current feature group.
          const kind = (p.options.find((o) => (PRESET_KINDS as string[]).includes(o)) as PresetKind | undefined) ?? ctx.presetKind;
          const preset = poolRef(presetRef(first), kind);
          const typedScope = p.options.find((o) => (SCOPES as string[]).includes(o)) as PresetScope | undefined;
          // Typed /global … wins; a new preset takes the Store settings' Preset Mode (selective is the engine's default).
          // An existing preset keeps its own mode (the engine uses it when none is sent).
          const exists = ctx.show.presets.some((x) => presetAddress(x) === preset);
          const dm = !exists && d?.presetMode && d.presetMode !== 'selective' ? d.presetMode : undefined;
          const scope = typedScope ?? dm;
          const pm = mode ?? (exists && d && d.ifNotEmpty !== 'ask' && d.ifNotEmpty !== 'release' ? d.ifNotEmpty : undefined);
          if (exists && !pm) return { commands: [], storeAsk: { kind: 'preset', preset, ...(p.label ? { name: p.label } : {}), ...(typedScope ? { scope: typedScope } : {}) } };
          return { commands: [{ cmd: 'store_preset', preset, ...output, ...presetKeep(d), ...(scope ? { scope } : {}), ...(pm ? { mode: pm } : {}), ...(p.label ? { name: p.label } : {}) }] };
        }
        default: throw new Error(`can't store a ${first.kind}`);
      }
    }

    case 'update': {
      if (!first) return { commands: [{ cmd: 'update' }] };
      switch (first.kind) {
        case 'cue': {
          const sequence = cueSequence(ctx, p);
          return { commands: [{ cmd: 'update', sequence, cue: single(first) }] };
        }
        case 'preset': return { commands: [{ cmd: 'update_preset', preset: poolRef(presetRef(first), ctx.presetKind) }] };
        case 'sequence': return { commands: [{ cmd: 'update', sequence: single(first) }] };
        case 'executor': {
          const id = execSequence(ctx, findExecutor(ctx, first.spans[0].from));
          if (id == null) throw new Error(`executor ${first.spans[0].from} has no sequence`);
          return { commands: [{ cmd: 'update', sequence: id }] };
        }
        default: throw new Error(`can't update a ${first.kind}`);
      }
    }

    case 'delete': {
      if (!first) throw new Error('Delete what?');
      const force = p.options.some((o) => NO_CONFIRM.includes(o));
      if (isPool(first.kind) && first.kind !== 'preset') {
        const def = POOLS[first.kind], ids = expand(first);
        if (first.kind === 'sequence' && !force) {
          const sequences = ctx.show.sequences.filter((s) => ids.includes(s.id)).map((s) => ({
            id: s.id, name: s.name,
            executors: ctx.show.executors.filter((e) => typeof e.assignment === 'object' && e.assignment && 'sequence' in e.assignment && e.assignment.sequence === s.id).map((e) => `${e.page}.${e.slot}`),
            running: !!ctx.running?.includes(s.id),
          })).filter((x) => x.executors.length || x.running);
          if (sequences.length) return { commands: [], deleteAsk: { sequences } };
        }
        if (def.home === 'ui') return { commands: [], pool: { kind: first.kind, op: 'delete', ids } };
        const commands = def.remove!(ids, force).map((e) => ({ cmd: 'edit', ...e }));
        // Objects in the ui map (macros, views, layouts) lose a deleted appearance too.
        return first.kind === 'appearance' ? { commands, appearance: { op: 'assign', look: null, ui: [] }, lookGone: ids } : { commands };
      }
      switch (first.kind) {
        case 'preset': {
          const ref = poolRef(presetRef(first), ctx.presetKind);
          const id = ctx.show.presets.find((x) => presetAddress(x) === ref)?.id;
          if (id === undefined) throw new Error(`no preset ${ref}`);
          return { commands: [{ cmd: 'edit', op: 'delete_preset', id, ...(force ? { force } : {}) }] };
        }
        case 'cue': {
          const sequence = cueSequence(ctx, p);
          const numbers = cueNumbers(first, ctx.show.sequences.find((s) => s.id === sequence));
          if (!numbers.length) throw new Error(`no such cue in sequence ${sequence}`);
          return { commands: numbers.map((number) => ({ cmd: 'edit', op: 'delete_cue', sequence, number })) };
        }
        case 'fixture': {
          const ids = expandFixtures(first);
          if (ids.some(isCell)) throw new Error('cells are part of their fixture; delete the whole fixture');
          return { commands: [{ cmd: 'edit', op: 'delete_fixtures', ids }] };
        }
        case 'executor':
          return { commands: [{ cmd: 'edit', op: 'clear_slot', ...execRef(ctx, first.spans[0].from) }] };
        case 'page':
          return { commands: [{ cmd: 'edit', op: 'delete_page', page: pageOf(ctx, first, p.label) }] };
        default: throw new Error(`can't delete a ${first.kind}`);
      }
    }

    case 'label': {
      if (!first || p.label === undefined) throw new Error('Label <object> <n> "name"');
      const cueObj = p.objects.find((o) => o.kind === 'cue');
      if (cueObj) {
        const sequence = cueSequence(ctx, p);
        const seq = ctx.show.sequences.find((s) => s.id === sequence);
        const numbers = cueNumbers(cueObj, seq).filter((n) => seq?.cues.some((c) => c.number === n));
        if (!numbers.length) throw new Error(`no such cue in sequence ${sequence}`);
        return { commands: numbers.map((number) => ({ cmd: 'edit', op: 'update_cue', sequence, number, name: p.label })) };
      }
      if (isPool(first.kind) && first.kind !== 'preset') {
        const id = single(first);
        if (POOLS[first.kind].home === 'ui') return { commands: [], pool: { kind: first.kind, op: 'label', id, name: p.label } };
        if (!poolItems(first.kind, ctx.show)!.some((x) => x.id === id)) throw new Error(`no ${POOLS[first.kind].word} ${id}`);
        return { commands: [{ cmd: 'edit', op: 'rename', pool: first.kind, id, name: p.label }] };
      }
      if (first.kind === 'page') return { commands: [{ cmd: 'edit', op: 'label_page', page: pageOf(ctx, first), name: p.label }] };
      // MA3: Label Executor names the sequence on it.
      if (first.kind === 'executor') {
        const id = execSequence(ctx, findExecutor(ctx, first.spans[0].from));
        if (id == null) throw new Error(`executor ${first.spans[0].from} holds no sequence`);
        return { commands: [{ cmd: 'edit', op: 'rename', pool: 'sequence', id, name: p.label }] };
      }
      if (first.kind === 'fixture') {
        const ids = expandFixtures(first);
        if (ids.some(isCell)) throw new Error('cells take their fixture\'s name; label the fixture');
        const names = numberedNames(p.label, ids.length);
        return {
          commands: ids.map((id, i) => {
            const f = ctx.show.fixtures.find((x) => x.id === id);
            if (!f) throw new Error(`no fixture ${id}`);
            return { cmd: 'edit', op: 'put_fixture', fixture: { ...f, name: names[i] } };
          }),
        };
      }
      if (first.kind !== 'preset') throw new Error(`can't label a ${first.kind}`);
      const ref = poolRef(presetRef(first), ctx.presetKind);
      const hit = ctx.show.presets.find((x) => presetAddress(x) === ref);
      if (!hit) throw new Error(`no preset ${ref}`);
      return { commands: [{ cmd: 'edit', op: 'rename', pool: 'preset', id: hit.id, name: p.label }] };
    }

    case 'assign': {
      const target = p.atObject ?? p.objects[1];
      // MA3 Assign Group 1 At Layout 2: the object becomes a layout element.
      if (target?.kind === 'layout' && first && ['group', 'preset', 'sequence', 'macro', 'view'].includes(first.kind)) {
        const id = first.kind === 'preset' ? first.spans[0].from : single(first);
        return { commands: [], layout: { op: 'assign', id: single(target), obj: { kind: first.kind as 'group', id } } };
      }
      if (first?.kind === 'view') {
        if (target?.kind !== 'viewbutton' || target.spans.length !== 1) throw new Error('Assign View <n> At ViewButton <screen>.<button>');
        const [a, b] = target.spans[0].from.split('.');
        return { commands: [], view: { op: 'assign', id: single(first), ...(b ? { screen: parseInt(a) } : {}), button: parseInt(b ?? a) } };
      }
      if (!first || target?.kind !== 'executor') throw new Error('Assign Sequence <n> At Executor <n>');
      const where = execRef(ctx, target.spans[0].from);
      const assignment = first.kind === 'sequence' ? { sequence: single(first) }
        : first.kind === 'group' ? { group_master: single(first) }
        : first.kind === 'master' ? { speed_master: speedMaster(first) } : null;
      if (!assignment) throw new Error('only a Sequence, a Group or a Master can be assigned');
      onSurface(ctx, where.slot);
      return { commands: [{ cmd: 'edit', op: 'assign', ...where, assignment, fader: 'master' }] };
    }

    case 'learn': {
      // MA3 Learn Master 3.1 / Learn Executor 1.11: tap tempo.
      if (first?.kind === 'master') return { commands: [{ cmd: 'learn', master: speedMaster(first) }] };
      if (first?.kind === 'executor') return { commands: [{ cmd: 'learn', ...execRef(ctx, first.spans[0].from) }] };
      throw new Error('Learn Master 3.<n> or Learn Executor <n>');
    }

    case 'speed1': case 'rate1': {
      // MA3 Speed1 Master 3.1 / Speed1 Executor 201: 60 BPM, fader in the
      // middle (on a sequence: its speed master and own speed). Rate1: 1:1;
      // Rate1 alone = the rate master.
      const cmd = p.verb;
      const name = cmd === 'speed1' ? 'Speed1' : 'Rate1';
      if (first?.kind === 'master') return { commands: [{ cmd, master: speedMaster(first) }] };
      if (first?.kind === 'executor') return { commands: first.spans.map((s) => ({ cmd, ...execRef(ctx, s.from) })) };
      if (!first && cmd === 'rate1') return { commands: [{ cmd }] };
      if (!first && ctx.selectedExecutor != null) return { commands: [{ cmd, executor: ctx.selectedExecutor }] };
      throw new Error(`${name} Master 3.<n> or ${name} Executor <n>`);
    }

    case 'go': case 'goback': case 'off': case 'pause': {
      const name = { go: 'go', goback: 'back', off: 'off', pause: 'pause' }[p.verb];
      if (!first) {
        // The selected executor; a selected sequence on no executor plays as itself.
        if (ctx.selectedExecutor != null) return { commands: [{ cmd: `executor_${name}`, executor: ctx.selectedExecutor }] };
        if (ctx.selectedSequence != null) return { commands: [{ cmd: name, sequence: ctx.selectedSequence }] };
        throw new Error('select a sequence first');
      }
      if (first.kind === 'executor') return { commands: [{ cmd: `executor_${name}`, ...execRef(ctx, first.spans[0].from) }] };
      if (first.kind === 'sequence') return { commands: [{ cmd: name, sequence: single(first) }] };
      // MA3 selection grid: Off + a fixture takes it out of the selection.
      if (p.verb === 'off' && first.kind === 'fixture') return { commands: [{ cmd: 'select', fixtures: p.objects.filter((o) => o.kind === 'fixture').flatMap((o) => expandFixtures(o, ctx.show)), mode: 'remove' }] };
      throw new Error(`${p.verb} needs an Executor or a Sequence`);
    }

    case 'fix': {
      // Fix Executor 3, Fix Executor 2.1 Thru 2.5 (toggles; /on and /off force it).
      if (first?.kind !== 'executor' && !(ctx.selectedExecutor != null && !first)) throw new Error('Fix Executor <n>');
      const on = p.options.includes('on') ? { on: true } : p.options.includes('off') ? { on: false } : {};
      const execs: Executor[] = [];
      if (!first) {
        const e = ctx.show.executors.find((x) => x.id === ctx.selectedExecutor);
        if (e) execs.push(e);
      } else {
        for (const s of first.spans) {
          const a = execRef(ctx, s.from);
          const b = s.to ? execRef(ctx, s.to) : a;
          for (let slot = a.slot; slot <= b.slot; slot++) {
            const e = findExecutor(ctx, `${a.page}.${slot}`);
            if (e) execs.push(e);
            else if (!s.to) throw new Error(`executor ${a.page}.${slot} is empty`);
          }
        }
      }
      if (!execs.length) throw new Error('no executors there');
      return { commands: execs.map((e) => ({ cmd: 'edit', op: 'fix_executor', page: e.page, slot: e.slot, ...on })) };
    }

    case 'copy': case 'move': {
      // MA3 asks when the target holds something; the pop-up runs the line again with an option.
      const opt = p.options.find((o) => (COPY_OPTIONS as string[]).includes(o)) as CopyOption | undefined;
      const ask = (target: string, options: CopyOption[]): Plan => {
        if (opt && !options.includes(opt)) throw new Error(`/${opt} does not work here; use ${options.map((o) => `/${o}`).join(' or ')}`);
        return { commands: [], copyAsk: { target, options } };
      };
      // Copy Group 6 At 20 /Into, Copy Preset 4.4 At 21.20 /Into, Copy MAtricks 4 At 20 /Into
      // (Pult, Layout busking): merge into the target, or take out if it holds it already.
      if (p.verb === 'copy' && p.options.includes('into') && (first?.kind === 'group' || first?.kind === 'preset' || first?.kind === 'matricks')) {
        const toRaw = p.atObject?.kind === first.kind ? String(p.atObject.spans[0]?.from) : p.at && 'level' in p.at ? (p.at.raw ?? String(p.at.level)) : undefined;
        if (toRaw === undefined) throw new Error('Copy <object> At <target> /Into');
        if (first.kind !== 'preset') return { commands: [{ cmd: 'edit', op: 'copy_into', pool: first.kind, from: single(first), to: Number(toRaw) }] };
        const find = (r: PresetRef) => ctx.show.presets.find((x) => presetAddress(x) === poolRef(r, ctx.presetKind));
        const a = find(presetRef(first)), b = find(toRaw.includes('.') ? toRaw : parseInt(toRaw));
        if (!a || !b) throw new Error(`no preset ${!a ? presetRef(first) : toRaw}`);
        return { commands: [{ cmd: 'edit', op: 'copy_into', pool: 'preset', from: a.id, to: b.id }] };
      }
      // Copy Layout 1.3 Thru 1.8 At Layout 2 (MA3 element address layout.element):
      // the elements go into layout 2; Move takes them out of layout 1.
      if (first?.kind === 'layout' && first.spans.some((s) => s.from.includes('.'))) {
        const Vb = p.verb === 'copy' ? 'Copy' : 'Move';
        const to = p.atObject?.kind === 'layout' ? single(p.atObject) : p.at && 'level' in p.at ? p.at.level : undefined;
        if (to === undefined || !Number.isInteger(to) || to < 1) throw new Error(`${Vb} Layout 1.3 Thru 1.8 At Layout <n>`);
        if (first.spans.some((s) => !s.from.includes('.'))) throw new Error(`${Vb} Layout: give elements as layout.element (Layout 1.3 + 1.5)`);
        const from = first.spans.map((s) => layoutElements(s.from, s.to));
        if (p.verb === 'move' && from.every((f) => f.layout === to)) throw new Error(`the elements are in layout ${to} already`);
        return { commands: [], layout: { op: 'copyElements', move: p.verb === 'move', from, to } };
      }
      // Move ViewButton 1.3 At 1.5 (or At 5, At ViewButton 2.5): the view on
      // button 3 goes to button 5; onto a full button the two swap. Copy puts
      // the same view on button 5 too. The view keeps its pool number.
      if (first?.kind === 'viewbutton') {
        const Vb = p.verb === 'copy' ? 'Copy' : 'Move';
        const btn = (r: string) => { const [a, b] = r.split('.'); const n = parseInt(b ?? a); if (!Number.isInteger(n) || n < 1) throw new Error(`no view button ${r}`); return { ...(b ? { screen: parseInt(a) } : {}), button: n }; };
        const toRaw = p.atObject?.kind === 'viewbutton' ? p.atObject.spans[0]?.from
          : p.at && 'level' in p.at ? (p.at.raw ?? String(p.at.level))
          : p.objects[1]?.kind === 'viewbutton' ? p.objects[1].spans[0]?.from : undefined;
        if (first.spans.length !== 1 || first.spans[0].to !== undefined || toRaw === undefined) throw new Error(`${Vb} ViewButton <screen>.<button> At <screen>.<button>`);
        return { commands: [], view: { op: p.verb === 'copy' ? 'copyButton' : 'moveButton', from: btn(first.spans[0].from), to: btn(String(toRaw)) } };
      }
      // Copy Page 1 At 3, Move Page 1 At 3. Onto a page that holds
      // executors: Copy asks to overwrite, Move shifts the pages on (MA3).
      if (first?.kind === 'page') {
        const to = p.at && 'level' in p.at ? p.at.level : p.atObject?.kind === 'page' ? single(p.atObject) : undefined;
        if (to === undefined) throw new Error(`${p.verb === 'copy' ? 'Copy' : 'Move'} Page <n> At <n>`);
        const from = pageOf(ctx, first);
        const used = new Set([...ctx.show.executors.map((e) => e.page), ...(ctx.show.pages ?? []).filter((x) => x.name).map((x) => x.number)]);
        if (from !== to && used.has(to)) {
          if (p.verb === 'copy') {
            if (opt !== 'overwrite') return ask(`Page ${to}`, ['overwrite']);
            return { commands: [{ cmd: 'edit_batch', edits: [{ op: 'delete_page', page: to }, { op: 'copy_page', from, to }] }] };
          }
          const temp = Math.max(...used) + 1;
          const moves = shiftMoves(used, from, to, temp);
          if (moves.some(([, b]) => b > MAX_PAGE)) throw new Error(`no room to shift pages past ${MAX_PAGE}`);
          return { commands: [{ cmd: 'edit_batch', edits: moves.map(([a, b]) => ({ op: 'move_page', from: a, to: b })) }] };
        }
        return { commands: [{ cmd: 'edit', op: p.verb === 'copy' ? 'copy_page' : 'move_page', from, to }] };
      }
      // Copy / Move Executor 1.101 At Executor 1.1 (or At 1.1, or without At):
      // onto an empty executor; between button (101+) and fader executors too.
      if (first?.kind === 'executor') {
        const Vb = p.verb === 'copy' ? 'Copy' : 'Move';
        const toRef = p.atObject?.kind === 'executor' ? p.atObject.spans[0]?.from
          : p.at && 'level' in p.at ? (p.at.raw ?? String(p.at.level))
          : p.objects[1]?.kind === 'executor' ? p.objects[1].spans[0]?.from : undefined;
        if (toRef === undefined) throw new Error(`${Vb} Executor <n> At Executor <n>`);
        const src = findExecutor(ctx, first.spans[0].from);
        if (!src) throw new Error(`executor ${first.spans[0].from} is empty`);
        const to = execRef(ctx, String(toRef));
        if (!Number.isInteger(to.page) || !Number.isInteger(to.slot) || to.page < 1 || to.slot < 1) throw new Error(`no executor ${toRef}`);
        if (to.page === src.page && to.slot === src.slot) throw new Error('that is the same executor');
        onSurface(ctx, to.slot);
        const taken = ctx.show.executors.find((e) => e.page === to.page && e.slot === to.slot);
        const edits: Record<string, unknown>[] = [{ op: 'assign', page: to.page, slot: to.slot, assignment: src.assignment, fader: src.fader ?? 'master', ...(src.keys ? { keys: src.keys } : {}) }];
        if (taken) {
          // Copy asks to overwrite; Move asks to swap the two (executors sit
          // in a fixed row, so nothing shifts on).
          const want: CopyOption = p.verb === 'copy' ? 'overwrite' : 'swap';
          if (opt !== want) return ask(`Executor ${to.page}.${to.slot}`, [want]);
          if (p.verb === 'move') {
            edits.push({ op: 'assign', page: src.page, slot: src.slot, assignment: taken.assignment, fader: taken.fader ?? 'master', ...(taken.keys ? { keys: taken.keys } : {}) });
            return { commands: [{ cmd: 'edit_batch', edits }] };
          }
        }
        if (p.verb === 'move') {
          if (src.fixed) edits.push({ op: 'fix_executor', page: to.page, slot: to.slot, on: true });
          edits.push({ op: 'clear_slot', page: src.page, slot: src.slot });
        }
        return { commands: [{ cmd: 'edit_batch', edits }] };
      }
      // Pool objects: Copy Group 3 At 7, Move Preset 4.3 At 4.9 (or At 9),
      // Copy View 2 At 5 … onto an empty slot of the same pool.
      const Verb = p.verb === 'copy' ? 'Copy' : 'Move';
      if (first && isPool(first.kind)) {
        const k = first.kind, def = POOLS[k];
        // Several objects: Move Preset 4.1 Thru 4.5 At 4.11, Copy Group 1 + 3 At 10.
        if (first.spans.length > 1 || first.spans.some((s) => s.to !== undefined)) return planPoolMany(p, ctx, first, opt, ask);
        const atSame = p.atObject?.kind === k ? single(p.atObject) : undefined;
        if (k === 'preset') {
          const ref = poolRef(presetRef(first), ctx.presetKind) as string;
          const src = ctx.show.presets.find((x) => presetAddress(x) === ref);
          if (!src) throw new Error(`no preset ${ref}`);
          const [pool] = ref.split('.');
          let to: number | undefined;
          if (p.at && 'preset' in p.at) {
            const t = poolRef(p.at.preset, ctx.presetKind) as string;
            if (t.split('.')[0] !== pool) throw new Error(`a preset stays in its pool: ${Verb} Preset ${ref} At ${pool}.<n>`);
            to = parseInt(t.split('.')[1]);
          } else if (p.at && 'level' in p.at && p.at.raw) {
            // At 1.12 (pool.number; parsed as text so 1.10 is not 1.1)
            const [tp, tn] = p.at.raw.split('.');
            if (tp !== pool) throw new Error(`a preset stays in its pool: ${Verb} Preset ${ref} At ${pool}.<n>`);
            to = Number(tn);
          } else if (p.at && 'level' in p.at) to = p.at.level;
          if (to === undefined || !Number.isInteger(to) || to < 1) throw new Error(`${Verb} Preset ${ref} At <n>`);
          const inPool = ctx.show.presets.filter((x) => presetAddress(x).split('.')[0] === pool);
          const num = (x: Preset) => Number(presetAddress(x).split('.')[1]);
          const there = inPool.find((x) => num(x) === to && x.id !== src.id);
          if (there && p.verb === 'copy') {
            if (opt !== 'merge' && opt !== 'overwrite') return ask(`Preset ${pool}.${to}`, def.copyOver);
            return { commands: [{ cmd: 'edit', op: 'copy_pool_item', pool: 'preset', from: src.id, to, mode: opt }] };
          }
          const addr = ([a, b]: [number, number]): [string, string] => [`${pool}.${a}`, `${pool}.${b}`];
          if (there) {
            const byNum = new Map(inPool.map((x) => [num(x), x.id]));
            const moves = shiftMoves(byNum.keys(), num(src), to, Math.max(...byNum.keys()) + 1);
            // Preset moves name the preset by id and the target by number.
            const idAt = new Map(byNum);
            const edits = moves.map(([a, b]) => { const id = idAt.get(a)!; idAt.delete(a); idAt.set(b, id); return { op: 'move_pool_item', pool: 'preset', from: id, to: b }; });
            return { commands: [{ cmd: 'edit_batch', edits }], follow: { kind: 'preset', moves: netMoves(moves).map(addr) } };
          }
          return { commands: [{ cmd: 'edit', op: `${p.verb}_pool_item`, pool: 'preset', from: src.id, to }], ...(p.verb === 'move' ? { follow: { kind: 'preset' as const, moves: [addr([num(src), to])] } } : {}) };
        }
        // Every other pool: one slot number each.
        const to = atSame ?? (p.at && 'level' in p.at ? p.at.level : undefined);
        if (to === undefined || !Number.isInteger(to) || to < 1) throw new Error(`${Verb} ${def.word} <n> At <n>`);
        const id = single(first);
        const items = poolItems(k, ctx.show, ctx.pools);
        // Views, macros and layouts: the screen copies them (it knows locks
        // and what follows); without its list here it checks there.
        if (def.home === 'ui') {
          const taken = items?.some((x) => x.id === to);
          if (taken && to !== id && p.verb === 'copy' && opt !== 'overwrite') return ask(`${def.word} ${to}`, def.copyOver);
          return { commands: [], pool: { kind: k, op: p.verb as 'copy' | 'move', id, to, ...(opt === 'overwrite' ? { overwrite: true } : {}) } };
        }
        const used = items!.map((x) => x.id);
        if (!used.includes(id)) throw new Error(`no ${def.word} ${id}`);
        const str = (m: [number, number][]) => m.map(([a, b]): [string, string] => [String(a), String(b)]);
        if (to !== id && used.includes(to)) {
          if (p.verb === 'copy') {
            if (!opt || !def.copyOver.includes(opt)) return ask(`${def.word} ${to}`, def.copyOver);
            return { commands: [{ cmd: 'edit', op: 'copy_pool_item', pool: k, from: id, to, mode: opt }] };
          }
          const moves = shiftMoves(used, id, to, Math.max(...used) + 1);
          return { commands: [{ cmd: 'edit_batch', edits: moves.map(([a, b]) => ({ op: 'move_pool_item', pool: k, from: a, to: b })) }], follow: { kind: k, moves: str(netMoves(moves)) } };
        }
        return { commands: [{ cmd: 'edit', op: `${p.verb}_pool_item`, pool: k, from: id, to }], ...(p.verb === 'move' && to !== id ? { follow: { kind: k, moves: str([[id, to]]) } } : {}) };
      }
      // Copy Cue 2 At 5, Move Cue 2 At 5 (Move renumbers), and to another
      // sequence: Copy Sequence 1 Cue 1 Thru At Sequence 2 Cue 1.
      if (first?.kind !== 'cue') throw new Error(`${Verb} Cue <n> At <n>`);
      return planCueCopy(p, ctx, first, opt, ask);
    }

    case 'release': case 'invert': case 'align': {
      // Fixture 3 Release, Group 2 Invert …: select first, then act.
      const sel = first || p.ifObject ? plan({ ...p, verb: undefined, at: undefined, fade: undefined, delay: undefined, attribute: undefined }, ctx).commands : [];
      if (p.verb === 'release') return { commands: [...sel, { cmd: 'release', attributes: attribute ? [attribute] : [] }] };
      if (p.verb === 'invert') return { commands: [...sel, { cmd: 'invert' }] };
      const m = toMatricks(ctx.matricks);
      const align = p.align !== undefined ? ALIGN_SYM[p.align]
        : ALIGN_ORDER[(ALIGN_ORDER.indexOf(m.align) + 1) % ALIGN_ORDER.length];
      return { commands: [...sel, { cmd: 'set_matricks', matricks: { ...m, align } }] };
    }

    case 'aligntransition': {
      // MA3: a name ("Sinus") or its number from 0; Next / Previous, bare = Next.
      if (first) throw new Error('AlignTransition takes "Linear", "Sinus", "Slow", "Fast", Next or Previous');
      const m = toMatricks(ctx.matricks), ids = TRANSITIONS.map((t) => t.id), w = p.transition ?? 'next';
      const by = w === 'next' ? 1 : w === 'previous' || w === 'prev' ? ids.length - 1 : 0;
      const to = by ? ids[(ids.indexOf(m.align_transition) + by) % ids.length]
        : TRANSITIONS.find((t, k) => t.id === w || t.sym.toLowerCase() === w || String(k) === w)?.id;
      if (!to) throw new Error(`no align transition "${p.transition}": Linear, Sinus, Slow or Fast`);
      return { commands: [{ cmd: 'set_matricks', matricks: { ...m, align_transition: to } }] };
    }

    case 'stomp': {
      // MA3 Stomp: phasers stop, their attributes hold the static value.
      // Objects name the fixtures (else the selection); FeatureGroup or
      // Attribute limit the attributes.
      let attributes: string[] = attribute ? [attribute] : [];
      if (p.feature !== undefined) {
        const g = FEATURE_GROUPS.find((x) => x.name.toLowerCase() === p.feature!.toLowerCase());
        if (!g) throw new Error(`no feature group "${p.feature}" (${FEATURE_GROUPS.map((x) => x.name).join(', ')})`);
        attributes = [...attributes, ...g.attributes];
      }
      const fixtures = p.objects.length ? [...new Set(p.objects.flatMap((o) => objectFixtures(ctx, o)))] : undefined;
      return { commands: [{ cmd: 'stomp', ...(fixtures ? { fixtures } : {}), attributes }] };
    }

    case 'set': {
      // MA3 Set … Property: cue tracking settings and sequence settings.
      if (!p.property) throw new Error('Set Cue <n> Property "Assert" "Assert", or Set Sequence <n> Property "Tracking" "On"');
      const name = p.property.name.toLowerCase().replace(/[\s_-]/g, '');
      const raw = p.property.value.trim();
      const v = raw.toLowerCase().replace(/[\s_-]/g, '');
      const yes = (cur: boolean | undefined) => {
        if (!v) return !cur;
        if (['on', 'yes', 'true', '1', 'enabled'].includes(v)) return true;
        if (['off', 'no', 'false', '0', 'disabled'].includes(v)) return false;
        throw new Error(`${p.property!.name} is On or Off`);
      };
      if (obj('master')) {
        // Pult addition: Set Master 3.1 Property "BPMSource" "Link" / "Manual".
        const m = speedMaster(obj('master')!);
        if (name !== 'bpmsource') throw new Error(`Set Master knows the property BPMSource, not "${p.property.name}"`);
        const src = v === 'link' || v === 'abletonlink' ? 'link' : v === 'manual' ? 'manual' : null;
        if (!src) throw new Error('BPMSource is Manual or Link');
        return { commands: [{ cmd: 'bpm_source', master: m, source: src }] };
      }
      if (obj('cue')) {
        const sequence = cueSequence(ctx, p);
        const seq = ctx.show.sequences.find((q) => q.id === sequence);
        if (!seq) throw new Error(`no sequence ${sequence}`);
        const numbers = cueNumbers(obj('cue')!, seq);
        const cues = numbers.map((n) => seq.cues.find((c) => c.number === n));
        if (!cues.length || cues.some((c) => !c)) throw new Error(`no such cue in sequence ${sequence}`);
        const fields = (c: (typeof seq.cues)[number]): Record<string, unknown> => {
          switch (name) {
            case 'assert': {
              const a = !v || v === 'none' || v === 'off' || v === 'no' ? 'none' : v === 'assert' || v === 'on' || v === 'yes' ? 'assert' : v === 'xassert' ? 'x_assert' : null;
              if (!a) throw new Error('Assert is None, Assert or X-Assert');
              return { assert: a };
            }
            case 'release': return { release: yes(c.release) };
            case 'break': {
              if (!v || ['none', 'off', 'no'].includes(v)) return { break: null };
              if (['all', 'on', 'yes'].includes(v)) return { break: [] };
              const kinds = raw.split(/[\s+,]+/).filter(Boolean).map((w) => {
                const g = FEATURE_GROUPS.find((f) => f.name.toLowerCase() === w.toLowerCase() || f.kind === w.toLowerCase());
                if (!g) throw new Error(`unknown feature group "${w}" (${FEATURE_GROUPS.map((f) => f.name).join(', ')})`);
                return g.kind;
              });
              return { break: [...new Set(kinds)] };
            }
            default: throw new Error(`Set Cue knows the properties Assert, Release and Break, not "${p.property!.name}"`);
          }
        };
        if (!seq.tracking) throw new Error(`sequence ${sequence} does not track; ${p.property.name} only changes what tracks`);
        return { commands: cues.map((c) => ({ cmd: 'edit', op: 'update_cue', sequence, number: c!.number, ...fields(c!) }) as Command) };
      }
      const sq = obj('sequence');
      if (!sq) throw new Error('Set needs a cue or a sequence, such as Set Sequence 1 Property "Tracking" "On"');
      const id = single(sq);
      const seq = ctx.show.sequences.find((q) => q.id === id);
      if (!seq) throw new Error(`no sequence ${id}`);
      const BOOL: Record<string, keyof Sequence> = { tracking: 'tracking', offwhenoverridden: 'off_when_overridden', wraparound: 'wrap', wrap: 'wrap',
        mib: 'mib', autostart: 'auto_start', autostop: 'auto_stop' };
      let f: Record<string, unknown>;
      if (BOOL[name]) f = { [BOOL[name]]: yes(seq[BOOL[name]] as boolean | undefined) };
      else if (name === 'priority') {
        const P = ['lowest', 'low', 'normal', 'high', 'highest'];
        if (!P.includes(v)) throw new Error('Priority is Lowest, Low, Normal, High or Highest');
        f = { priority: v };
      } else if (name === 'offfade' || name === 'offtime') {
        const n = parseFloat(v);
        if (!(n >= 0)) throw new Error('OffFade needs seconds, such as Set Sequence 1 Property "OffFade" 3');
        f = { off_fade: n };
      } else throw new Error(`Set Sequence knows Tracking, OffWhenOverridden, WrapAround, Priority, MIB, AutoStart, AutoStop and OffFade, not "${p.property.name}"`);
      return { commands: [{ cmd: 'edit', op: 'update_sequence', id, ...f } as Command] };
    }

    case 'lock': case 'unlock': {
      const locks = (pool: 'shape' | 'preset', ids: number[]) => ({ commands: ids.map((id) => ({ cmd: 'edit', op: 'lock', pool, id, lock: p.verb === 'lock' }) as Command) });
      if (first?.kind === 'shape') return locks('shape', expand(first));
      if (first?.kind === 'preset') return locks('preset', presetsIn(first, ctx));
      if (first?.kind !== 'view') throw new Error(`${p.verb === 'lock' ? 'Lock' : 'Unlock'} View <n>, Preset <n> or Shape <n> (Pult locks views, presets and shapes so far)`);
      return { commands: [], view: { op: 'lock', ids: expand(first), lock: p.verb === 'lock' } };
    }

    case 'block': case 'unblock': {
      if (first?.kind !== 'cue') throw new Error(`${p.verb === 'block' ? 'Block' : 'Unblock'} Cue <n>`);
      const sequence = cueSequence(ctx, p);
      const seq = ctx.show.sequences.find((s) => s.id === sequence);
      if (seq && !seq.tracking) throw new Error(`sequence ${sequence} does not track; its cues already hold all their values`);
      const numbers = cueNumbers(first, seq);
      if (!numbers.length || numbers.some((n) => !seq?.cues.some((c) => c.number === n))) throw new Error(`no such cue in sequence ${sequence}`);
      return { commands: numbers.map((number) => ({ cmd: 'edit', op: `${p.verb}_cue`, sequence, number })) };
    }

    case 'cook': {
      // MA3 Cook: recipe lines become fixed lines. Cook Cue 3 (of the selected
      // sequence), Cook Cue 3 Sequence 2, Cook Sequence 2 (all its cues).
      const cue = obj('cue');
      const sq = obj('sequence');
      if (!cue && !sq) throw new Error('Cook Cue <n> or Cook Sequence <n>');
      const sequence = cue ? cueSequence(ctx, p) : single(sq!);
      const seq = ctx.show.sequences.find((s) => s.id === sequence);
      if (!seq) throw new Error(`no sequence ${sequence}`);
      if (!cue) return { commands: [{ cmd: 'edit', op: 'cook', sequence }] };
      const numbers = cueNumbers(cue, seq);
      if (!numbers.length || numbers.some((n) => !seq.cues.some((c) => c.number === n))) throw new Error(`no such cue in sequence ${sequence}`);
      return { commands: numbers.map((number) => ({ cmd: 'edit', op: 'cook', sequence, number })) };
    }

    case 'blind': case 'highlight': case 'freeze':
      return { commands: [{ cmd: p.verb, on: !ctx.modes?.[p.verb] }] };

    case 'preview': {
      const cue = obj('cue');
      if (!cue) {
        if (ctx.modes?.preview) return { commands: [{ cmd: 'preview', sequence: null }] };
        throw new Error('Preview Cue <n>');
      }
      return { commands: [{ cmd: 'preview', sequence: cueSequence(ctx, p), cue: single(cue) }] };
    }

    case 'progtime': {
      // ProgTime 2: programmer fades take 2 s; ProgTime alone or 0: off.
      const n = first?.spans.length ? single(first) : 0;
      return { commands: [{ cmd: 'programmer_fade', seconds: n }] };
    }

    case 'goto': {
      // Goto Cue 3, Goto Cue 3 Sequence 2, Goto Sequence 2 Cue 3, Goto Cue 3 Executor 1.
      const cue = obj('cue');
      if (!cue) throw new Error('Goto Cue <n>');
      const sequence = cueSequence(ctx, p);
      const seq = ctx.show.sequences.find((s) => s.id === sequence);
      const n = single(cue);
      const index = seq?.cues.findIndex((c) => c.number === n) ?? -1;
      if (index < 0) throw new Error(`no cue ${n} in sequence ${sequence}`);
      return { commands: [{ cmd: 'goto', sequence, cue: index }] };
    }

    case 'load': {
      // MA3 Load: Load Cue 3 (selected sequence), Load Sequence 2 Cue 3, Load Cue 3 Executor 1.
      // The next Go (or Flash / Temp from off) starts there.
      const cue = obj('cue');
      if (!cue) throw new Error('Load Cue <n>');
      const sequence = cueSequence(ctx, p);
      const seq = ctx.show.sequences.find((s) => s.id === sequence);
      const number = single(cue);
      if (!seq?.cues.some((c) => c.number === number)) throw new Error(`no cue ${number} in sequence ${sequence}`);
      return { commands: [{ cmd: 'load', sequence, number }] };
    }
  }

  // Fixture 301 Patch 1.15: staged in the Patch draft, back to back.
  if (p.patch !== undefined) {
    if (first?.kind !== 'fixture') throw new Error('Fixture <n> Patch <universe>.<address>');
    const ids = expandFixtures(first);
    if (ids.some(isCell)) throw new Error('patch whole fixtures; cells move with their fixture');
    const nums = ids as number[];
    const missing = nums.filter((id) => !ctx.show.fixtures.some((f) => f.id === id));
    if (missing.length) throw new Error(`no fixture ${missing.join(', ')}`);
    if (p.patch === '-') return { commands: [], patch: { fixtures: nums, address: null } };
    const [u, a] = p.patch.includes('.') ? p.patch.split('.').map(Number) : [null, Number(p.patch)];
    const universe = u ?? ctx.show.fixtures.find((f) => f.id === nums[0])?.patch?.universe ?? 1;
    if (!(universe >= 1) || !(a >= 1 && a <= 512)) throw new Error('addresses are universe.1 to universe.512');
    return { commands: [], patch: { fixtures: nums, address: { universe, address: a } } };
  }

  // No verb: select things, then apply At.
  if (!first) {
    // If Group 2 alone: narrow the current selection.
    if (ifSet) {
      const keep = ctx.selection.filter((f) => ifSet.has(String(f)));
      if (!keep.length) throw new Error('If leaves no fixtures selected');
      cmds.push({ cmd: 'select', fixtures: keep, mode: 'replace' });
    }
    at();
    return { commands: cmds };
  }
  if (ifSet && first.kind !== 'fixture' && first.kind !== 'group') throw new Error('If narrows a selection of fixtures or groups');
  if (ifSet && first.kind === 'group') {
    const keep = objectFixtures(ctx, { ...first, spans: first.spans.filter((s) => s.sign === 1) }).filter((f) => ifSet.has(String(f)));
    if (!keep.length) throw new Error('If leaves no fixtures selected');
    cmds.push({ cmd: 'select', fixtures: keep, mode: 'add' });
    at();
    return { commands: cmds };
  }
  // "Group 1 - Fixture 3", "Fixture 1 + Group 2": every selection object counts.
  const selecting = first.kind === 'fixture' || first.kind === 'group';
  const objs = selecting ? p.objects : [first];
  if (selecting && objs.some((o) => o.kind !== 'fixture' && o.kind !== 'group')) throw new Error('mix only fixtures and groups in a selection');
  for (const first of objs) switch (first.kind) {
    case 'fixture': {
      // Fixtures add to the selection, as on MA3; "-" takes them out again.
      const known = (id: FixtureId) => unitExists(ctx.show, id);
      const add = expandFixtures(first, ctx.show);
      const removed = first.spans.filter((s) => s.sign === -1).flatMap((s) => expandFixtures({ kind: 'fixture', spans: [{ ...s, sign: 1 }] }, ctx.show));
      const unknown = [...add, ...removed].filter((id) => !known(id));
      if (unknown.length === add.length + removed.length) throw new Error(`no fixture ${unknown.join(', ')}`);
      const addOk = add.filter(known).filter((id) => !ifSet || ifSet.has(String(id)));
      if (ifSet && !addOk.length) throw new Error('If leaves no fixtures selected');
      const remOk = removed.filter((id) => known(id) && !addOk.includes(id));
      if (addOk.length) cmds.push({ cmd: 'select', fixtures: addOk, mode: 'add' });
      if (remOk.length) cmds.push({ cmd: 'select', fixtures: remOk, mode: 'remove' });
      break;
    }
    case 'group': {
      // Groups stay groups in the selection, so presets on them become recipes.
      for (const s of first.spans) {
        for (const g of expand({ kind: 'group', spans: [{ ...s, sign: 1 }] })) {
          if (!ctx.show.groups.some((x) => x.id === g)) throw new Error(`no group ${g}`);
          cmds.push({ cmd: 'select_group', group: g, mode: s.sign === 1 ? 'add' : 'remove' });
        }
      }
      break;
    }
    case 'preset':
      cmds.push({ cmd: ctx.stepped ? 'apply_preset_stepped' : 'apply_preset', preset: poolRef(presetRef(first), ctx.presetKind) });
      break;
    case 'executor': {
      const e = findExecutor(ctx, first.spans[0].from);
      if (!e) throw new Error(`executor ${first.spans[0].from} is empty`);
      return { commands: [], selectExecutor: e.id };
    }
    case 'page': {
      // Page 2, Page "Band", Page + / Page -.
      if (p.step) return { commands: [{ cmd: 'page', page: Math.min(MAX_PAGE, Math.max(1, ctx.page + p.step)) }] };
      return { commands: [{ cmd: 'page', page: pageOf(ctx, first, p.label) }] };
    }
    // View / Macro / Layout / MAtricks / Shape / Appearance n: the screen calls it (pools.ts, ui.svelte.ts).
    case 'view': case 'macro': case 'layout': case 'matricks': case 'shape': case 'appearance':
      return { commands: [], pool: { kind: first.kind, op: 'call', id: poolId(first) } };
    case 'master': {
      // MA3 Master 3.1 At 50 (fader %, 50 = normal) / At BPM 120.
      const m = speedMaster(first);
      if (p.bpm !== undefined) return { commands: [{ cmd: 'speed_bpm', master: m, bpm: p.bpm > 0 ? p.bpm : null }] };
      if (p.at && 'level' in p.at) return { commands: [{ cmd: 'speed_level', master: m, value: clamp01(p.at.level / 100) }] };
      throw new Error(`Master 3.${m} At <percent> or At BPM <n>`);
    }
    case 'sequence': {
      // MA3: Sequence 3 (or Select Sequence 3) makes it the selected sequence,
      // whether or not it sits on an executor.
      const id = single(first);
      if (!ctx.show.sequences.some((x) => x.id === id)) throw new Error(`no sequence ${id}`);
      return { commands: [], selectSequence: id };
    }
    default:
      throw new Error(`${first.kind} needs a verb, such as Store or Goto`);
  }
  at();
  return { commands: cmds };
}

const clamp01 = (v: number) => Math.max(0, Math.min(1, v));

/** MA3 Master 3.n: speed master n (1-16). Other master categories are not in Pult yet. */
function speedMaster(o: ObjRef): number {
  const from = o.spans[0]?.from ?? '';
  const [cat, n] = from.split('.');
  if (o.spans.length !== 1 || o.spans[0].to || n === undefined) throw new Error('Master needs category and number, such as Master 3.1 (speed master 1)');
  if (cat !== '3') throw new Error(`Master ${cat}.x: only speed masters (3.x) so far`);
  const m = parseInt(n);
  if (!(m >= 1 && m <= 16)) throw new Error('speed masters are 3.1 to 3.16');
  return m;
}
