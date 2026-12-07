// A small MA3-style command line. `parse` turns text into a structured
// command; `plan` turns that into engine API calls using the current show
// and state. Both are pure so they can be tested without an engine.

import type { ViewAction } from './layout';
import { PRESET_POOLS, presetAddress, type Command, type Executor, type FixtureId, type PresetKind, type Sequence, type Show } from './types';
import { cellCount, fid, isCell, modeOf, parts, unitExists } from './fixtureId';

export type ObjectKind = 'fixture' | 'group' | 'preset' | 'phaser' | 'sequence' | 'cue' | 'executor' | 'page' | 'view' | 'viewbutton' | 'macro';
export type Verb =
  | 'store' | 'update' | 'delete' | 'label' | 'assign' | 'go' | 'goback' | 'off' | 'pause' | 'goto'
  | 'clear' | 'oops' | 'edit' | 'copy' | 'move' | 'blind' | 'highlight' | 'freeze' | 'preview' | 'progtime';

/** One number or a range; `sign` -1 removes from a selection. */
export interface Span { from: string; to?: string; sign: 1 | -1 }
export interface ObjRef { kind: ObjectKind; spans: Span[] }
/** A preset as the engine takes it: id (3) or pool address ("4.3"). */
export type PresetRef = number | string;
/** `At 0 Thru 100` fans: `to` is the level of the last fixture. */
export type AtValue = { level: number; to?: number } | { preset: PresetRef };

export interface Parsed {
  verb?: Verb;
  objects: ObjRef[];
  at?: AtValue;
  /** Second object after At, for `Assign Sequence 3 At Executor 5`. */
  atObject?: ObjRef;
  label?: string;
  options: string[];
  /** `Fixture 301 Patch 1.15`: the address after Patch ("1.15", "15", or "-" to unpatch). */
  patch?: string;
}

// Words the operator may type, with MA3's usual short forms.
const WORDS: Record<string, { obj?: ObjectKind; verb?: Verb; word?: string }> = {};
const add = (names: string[], v: { obj?: ObjectKind; verb?: Verb; word?: string }) =>
  names.forEach((n) => (WORDS[n] = v));
add(['fixture', 'fix', 'fi', 'f'], { obj: 'fixture' });
add(['group', 'gro', 'gr', 'g'], { obj: 'group' });
add(['preset', 'pre', 'pr', 'p'], { obj: 'preset' });
add(['phaser', 'pha', 'ph'], { obj: 'phaser' });
add(['sequence', 'sequ', 'seq', 'sq'], { obj: 'sequence' });
add(['cue', 'cu', 'c'], { obj: 'cue' });
add(['executor', 'exec', 'exe', 'ex', 'e'], { obj: 'executor' });
add(['page', 'pag', 'pa'], { obj: 'page' });
add(['view', 'vie', 'vi'], { obj: 'view' });
add(['viewbutton', 'viewbut', 'viewb', 'vb'], { obj: 'viewbutton' });
add(['macro', 'mac', 'ma'], { obj: 'macro' });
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
add(['at', '@'], { word: 'at' });
add(['thru', 'through', 't'], { word: 'thru' });
add(['full'], { word: 'full' });
add(['zero'], { word: 'zero' });
add(['+'], { word: '+' });
add(['-'], { word: '-' });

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
  const toks = tokenize(text);
  const p: Parsed = { objects: [], options: [] };
  let i = 0;
  let afterAt = false;
  let current: ObjRef | null = null;
  let pendingSign: 1 | -1 = 1;
  let signPending = false;
  const num = (t: string | undefined) => t !== undefined && /^\d+(\.\d+)?$/.test(t);

  while (i < toks.length) {
    const raw = toks[i];
    const t = raw.toLowerCase();
    if (raw.startsWith('"')) { p.label = raw.slice(1); i++; continue; }
    if (t.startsWith('/')) { p.options.push(t.slice(1)); i++; continue; }
    // Label Group 3 MA wash: once the object has its number, the rest is the
    // name, even where it starts with a word such as MA (Macro).
    const lastObj = p.objects[p.objects.length - 1];
    // Only Thru / + / - followed by a number still extend the object, so
    // names such as "Full stage", "T bar" or "At front" work too.
    const op = WORDS[t]?.word;
    const extends_ = (op === 'thru' || op === '+' || op === '-') && num(toks[i + 1]);
    if (p.verb === 'label' && p.label === undefined && lastObj?.spans.length && !num(t) && !extends_) {
      p.label = toks.slice(i).join(' '); break;
    }
    const w = WORDS[t];
    if (w?.verb) {
      if (p.verb || p.objects.length) throw new Error(`"${raw}" must come first`);
      p.verb = w.verb; i++; continue;
    }
    if (w?.obj) {
      // "Group 1 + Group 3" continues the same list, as "Group 1 + 3" does.
      if ((current as ObjRef | null)?.kind === w.obj && signPending) { signPending = false; i++; continue; }
      current = { kind: w.obj, spans: [] };
      if (afterAt) p.atObject = current; else p.objects.push(current);
      pendingSign = 1;
      i++; continue;
    }
    if (w?.word === 'at') {
      if (afterAt) throw new Error('At given twice');
      afterAt = true; current = null; i++;
      const n = toks[i]?.toLowerCase();
      if (n === 'full') { p.at = { level: 100 }; i++; }
      else if (n === 'zero') { p.at = { level: 0 }; i++; }
      else if (num(n)) { p.at = { level: parseFloat(n!) }; i++; }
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
    if (w?.word === '+' || w?.word === '-') { pendingSign = w.word === '+' ? 1 : -1; signPending = true; i++; continue; }
    if (w?.word === 'thru') {
      const last = current?.spans[current.spans.length - 1];
      if (!last || !num(toks[i + 1])) throw new Error('Thru needs a number on both sides');
      last.to = toks[i + 1]; i += 2; continue;
    }
    if (num(t)) {
      // A bare number at the start means Fixture, as on MA3.
      if (!current) {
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

// ------------------------------------------------------------------ plan ----

export interface Context {
  show: Show;
  selection: FixtureId[];
  page: number;
  /** Executor the operator selected on screen (target for Store Cue / Go). */
  selectedExecutor: number | null;
  /** Preset kind for Store Preset when no /option says otherwise. */
  presetKind: PresetKind;
  /** Programmer modes now on, for the toggling keywords. */
  modes?: { blind?: boolean; highlight?: boolean; freeze?: boolean; preview?: boolean };
  /** Cue being edited in Blind (Edit Cue), if any. */
  editing?: { sequence: number; number: number } | null;
}

/** Store into something that exists without an option: the Store options pop-up asks. */
export type StoreAsk =
  | { kind: 'cue'; sequence: number; number: number; name?: string; cueOnly?: boolean }
  | { kind: 'preset'; preset: PresetRef; name?: string; scope?: PresetScope };
export type PresetScope = 'selective' | 'global' | 'universal';
const SCOPES: PresetScope[] = ['selective', 'global', 'universal'];
const STORE_MODES = ['merge', 'overwrite', 'remove', 'create'];

export interface Plan {
  commands: Command[];
  /** UI-only effects, such as selecting an executor. */
  selectExecutor?: number;
  /** A view command, carried out by the screen, not the engine. */
  view?: ViewAction;
  /** Open this phaser in the phaser editor. */
  editPhaser?: number;
  /** Stage a patch change in the Patch draft (Fixture 301 Patch 1.15). */
  patch?: { fixtures: number[]; address: { universe: number; address: number } | null };
  /** A macro command, carried out by the screen. */
  macro?: MacroAction;
  /** Ask with the Store options pop-up instead of storing. */
  storeAsk?: StoreAsk;
  /** Edit Cue: load the cue into the programmer and work in Blind. */
  editCue?: { sequence: number; number: number };
}

export type MacroAction =
  | { op: 'run'; id: number }
  | { op: 'edit'; id: number }
  | { op: 'delete'; ids: number[] }
  | { op: 'label'; id: number; name: string };

export function findExecutor(ctx: Context, ref: string): Executor | undefined {
  const [a, b] = ref.split('.');
  const page = b ? parseInt(a) : ctx.page;
  const slot = parseInt(b ?? a);
  return ctx.show.executors.find((e) => e.page === page && e.slot === slot);
}

function execRef(ctx: Context, ref: string): { page: number; slot: number } {
  const [a, b] = ref.split('.');
  return { page: b ? parseInt(a) : ctx.page, slot: parseInt(b ?? a) };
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
  // MA3 always has a selected executor; without one, executor 1.1.
  const sel = ctx.show.executors.find((e) => e.id === ctx.selectedExecutor)
    ?? ctx.show.executors.find((e) => e.page === 1 && e.slot === 1);
  const id = execSequence(ctx, sel);
  if (id == null) throw new Error('select an executor first, or add Sequence <n>');
  return id;
}

const PRESET_KINDS: PresetKind[] = ['dimmer', 'position', 'gobo', 'color', 'beam', 'focus', 'control', 'all'];

/**
 * A bare preset number means that number in the current feature group's
 * pool, as tapping a tile in the dynamic preset pool does: with Color up,
 * Preset 3 is Preset 4.3. Without this a bare number was the engine's
 * internal id, so Store Preset 5 could make a second 4.5.
 */
export function poolRef(ref: PresetRef, kind: PresetKind): PresetRef {
  if (typeof ref === 'string') return ref;
  const pool = PRESET_POOLS.find((p) => p.kind === kind)?.pool ?? 21;
  return `${pool}.${ref}`;
}

/** Cue numbers an object names, read against the sequence's cues (Thru takes every cue in between). */
function cueNumbers(o: ObjRef, seq: Sequence | undefined): number[] {
  const out: number[] = [];
  for (const s of o.spans) {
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

export function plan(p: Parsed, ctx: Context): Plan {
  const cmds: Command[] = [];
  const first = p.objects[0];
  const obj = (k: ObjectKind) => p.objects.find((o) => o.kind === k);
  const at = () => {
    if (!p.at) return;
    if ('preset' in p.at) cmds.push({ cmd: 'apply_preset', preset: poolRef(p.at.preset, ctx.presetKind) });
    else if (p.at.to !== undefined) cmds.push({ cmd: 'fan_attribute', attribute: 'Dimmer', from: clamp01(p.at.level / 100), to: clamp01(p.at.to / 100) });
    else cmds.push({ cmd: 'set_attribute', attribute: 'Dimmer', value: clamp01(p.at.level / 100) });
  };

  switch (p.verb) {
    case 'clear': return { commands: [{ cmd: 'clear' }] };
    case 'oops': return { commands: [{ cmd: 'oops' }] };
    case 'edit': {
      if (first?.kind === 'macro') return { commands: [], macro: { op: 'edit', id: single(first) } };
      if (first?.kind === 'cue') {
        const sequence = cueSequence(ctx, p);
        const number = single(first);
        if (!ctx.show.sequences.find((s) => s.id === sequence)?.cues.some((c) => c.number === number)) throw new Error(`no cue ${number} in sequence ${sequence}`);
        return { commands: [], editCue: { sequence, number } };
      }
      if (first?.kind !== 'phaser') throw new Error('Edit what? Edit Cue <n>, Edit Phaser <n> or Edit Macro <n>');
      const id = single(first);
      if (!ctx.show.phasers.some((x) => x.id === id)) throw new Error(`phaser ${id} is empty; tap an empty tile in the phaser editor to make one`);
      return { commands: [], editPhaser: id };
    }

    case 'store': {
      if (!first) throw new Error('Store what? Cue, Sequence, Group, Preset, Executor or View');
      if (first.kind === 'view') return { commands: [], view: { op: 'store', ...(first.spans.length ? { id: single(first) } : {}), ...(p.label !== undefined ? { name: p.label } : {}) } };
      if (first?.kind === 'macro') return { commands: [], macro: { op: 'edit', id: single(first) } };
      const mode = p.options.find((o) => STORE_MODES.includes(o));
      const cueOnly = p.options.includes('cueonly');
      switch (first.kind) {
        case 'cue': case 'sequence': {
          // Store Cue 5, Store Cue 5 Sequence 2, Store Sequence 2 Cue 5;
          // without a cue number the engine stores the next whole cue.
          // While editing a cue in Blind, a bare Store Cue means that cue.
          const cue = obj('cue');
          const editing = ctx.editing && !cue?.spans.length && !obj('sequence') ? ctx.editing : null;
          const sequence = editing ? editing.sequence : cueSequence(ctx, p);
          const number = editing ? editing.number : cue?.spans.length ? single(cue) : undefined;
          const exists = number !== undefined && !!ctx.show.sequences.find((s) => s.id === sequence)?.cues.some((c) => c.number === number);
          if (exists && !mode) return { commands: [], storeAsk: { kind: 'cue', sequence, number: number!, ...(p.label ? { name: p.label } : {}), ...(cueOnly ? { cueOnly } : {}) } };
          return { commands: [{ cmd: 'store_cue', sequence, ...(number !== undefined ? { number } : {}), ...(mode ? { mode } : {}), ...(cueOnly ? { cue_only: true } : {}), ...(p.label ? { name: p.label } : {}) }] };
        }
        case 'executor': {
          const ref = first.spans[0].from;
          const e = findExecutor(ctx, ref);
          const seq = execSequence(ctx, e);
          if (e && seq == null) throw new Error(`executor ${ref} holds no sequence`);
          if (seq != null) return { commands: [{ cmd: 'store_cue', sequence: seq, ...(mode ? { mode } : {}) }] };
          // Empty slot: a new sequence, then put it on the executor.
          const id = Math.max(0, ...ctx.show.sequences.map((s) => s.id)) + 1;
          const { page, slot } = execRef(ctx, ref);
          return { commands: [
            { cmd: 'store_cue', sequence: id, ...(p.label ? { name: p.label } : {}) },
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
          const scope = p.options.find((o) => (SCOPES as string[]).includes(o)) as PresetScope | undefined;
          const exists = ctx.show.presets.some((x) => presetAddress(x) === preset);
          if (exists && !mode) return { commands: [], storeAsk: { kind: 'preset', preset, ...(p.label ? { name: p.label } : {}), ...(scope ? { scope } : {}) } };
          return { commands: [{ cmd: 'store_preset', preset, ...(scope ? { scope } : {}), ...(mode ? { mode } : {}), ...(p.label ? { name: p.label } : {}) }] };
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
      const force = p.options.includes('force');
      if (first.kind === 'view') return { commands: [], view: { op: 'delete', ids: expand(first) } };
      if (first.kind === 'macro') return { commands: [], macro: { op: 'delete', ids: expand(first) } };
      switch (first.kind) {
        case 'group': case 'phaser': case 'sequence':
          return { commands: expand(first).map((id) => ({ cmd: 'edit', op: `delete_${first.kind}`, id, ...(force ? { force } : {}) })) };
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
        default: throw new Error(`can't delete a ${first.kind}`);
      }
    }

    case 'label': {
      if (!first || p.label === undefined) throw new Error('Label <object> <n> "name"');
      if (first.kind === 'view') return { commands: [], view: { op: 'label', id: single(first), name: p.label } };
      if (first.kind === 'macro') return { commands: [], macro: { op: 'label', id: single(first), name: p.label } };
      if (!['group', 'preset', 'sequence', 'phaser'].includes(first.kind)) throw new Error(`can't label a ${first.kind}`);
      let id = single(first);
      if (first.kind === 'preset') {
        const ref = poolRef(presetRef(first), ctx.presetKind);
        const hit = ctx.show.presets.find((x) => presetAddress(x) === ref);
        if (!hit) throw new Error(`no preset ${ref}`);
        id = hit.id;
      }
      return { commands: [{ cmd: 'edit', op: 'rename', pool: first.kind, id, name: p.label }] };
    }

    case 'assign': {
      const target = p.atObject ?? p.objects[1];
      if (first?.kind === 'view') {
        if (target?.kind !== 'viewbutton' || target.spans.length !== 1) throw new Error('Assign View <n> At ViewButton <screen>.<button>');
        const [a, b] = target.spans[0].from.split('.');
        return { commands: [], view: { op: 'assign', id: single(first), ...(b ? { screen: parseInt(a) } : {}), button: parseInt(b ?? a) } };
      }
      if (!first || target?.kind !== 'executor') throw new Error('Assign Sequence <n> At Executor <n>');
      const where = execRef(ctx, target.spans[0].from);
      const assignment = first.kind === 'sequence' ? { sequence: single(first) }
        : first.kind === 'group' ? { group_master: single(first) } : null;
      if (!assignment) throw new Error('only a Sequence or a Group can be assigned');
      return { commands: [{ cmd: 'edit', op: 'assign', ...where, assignment, fader: 'master' }] };
    }

    case 'go': case 'goback': case 'off': case 'pause': {
      const name = { go: 'go', goback: 'back', off: 'off', pause: 'pause' }[p.verb];
      if (!first) {
        if (ctx.selectedExecutor == null) throw new Error('select an executor first');
        return { commands: [{ cmd: `executor_${name}`, executor: ctx.selectedExecutor }] };
      }
      if (first.kind === 'executor') return { commands: [{ cmd: `executor_${name}`, ...execRef(ctx, first.spans[0].from) }] };
      if (first.kind === 'sequence') return { commands: [{ cmd: name, sequence: single(first) }] };
      throw new Error(`${p.verb} needs an Executor or a Sequence`);
    }

    case 'copy': case 'move': {
      // Copy Cue 2 At 5, Move Cue 2 At 5 (Move renumbers).
      if (first?.kind !== 'cue') throw new Error(`${p.verb === 'copy' ? 'Copy' : 'Move'} Cue <n> At <n>`);
      const sequence = cueSequence(ctx, p);
      const to = p.at && 'level' in p.at ? p.at.level : p.atObject?.kind === 'cue' ? single(p.atObject) : undefined;
      if (to === undefined) throw new Error(`${p.verb === 'copy' ? 'Copy' : 'Move'} Cue <n> At <n>`);
      const number = single(first);
      return { commands: [p.verb === 'copy'
        ? { cmd: 'edit', op: 'copy_cue', sequence, number, to }
        : { cmd: 'edit', op: 'renumber_cue', sequence, number, to }] };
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
    if (p.at) { at(); return { commands: cmds }; }
    return { commands: [] };
  }
  switch (first.kind) {
    case 'fixture': {
      // Fixtures add to the selection, as on MA3; "-" takes them out again.
      const known = (id: FixtureId) => unitExists(ctx.show, id);
      const add = expandFixtures(first, ctx.show);
      const removed = first.spans.filter((s) => s.sign === -1).flatMap((s) => expandFixtures({ kind: 'fixture', spans: [{ ...s, sign: 1 }] }, ctx.show));
      const unknown = [...add, ...removed].filter((id) => !known(id));
      if (unknown.length === add.length + removed.length) throw new Error(`no fixture ${unknown.join(', ')}`);
      const addOk = add.filter(known);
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
      cmds.push({ cmd: 'apply_preset', preset: poolRef(presetRef(first), ctx.presetKind) });
      break;
    case 'phaser':
      cmds.push({ cmd: 'apply_phaser', phaser: single(first) });
      break;
    case 'executor': {
      const e = findExecutor(ctx, first.spans[0].from);
      if (!e) throw new Error(`executor ${first.spans[0].from} is empty`);
      return { commands: [], selectExecutor: e.id };
    }
    case 'page':
      return { commands: [{ cmd: 'page', page: single(first) }] };
    case 'view':
      return { commands: [], view: { op: 'recall', id: single(first) } };
    case 'macro':
      return { commands: [], macro: { op: 'run', id: single(first) } };
    case 'sequence': {
      const id = single(first);
      const e = ctx.show.executors.find((x) => execSequence(ctx, x) === id);
      if (!e) throw new Error(`sequence ${id} is on no executor`);
      return { commands: [], selectExecutor: e.id };
    }
    default:
      throw new Error(`${first.kind} needs a verb, such as Store or Goto`);
  }
  at();
  return { commands: cmds };
}

const clamp01 = (v: number) => Math.max(0, Math.min(1, v));
