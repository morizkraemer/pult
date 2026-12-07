// A small MA3-style command line. `parse` turns text into a structured
// command; `plan` turns that into engine API calls using the current show
// and state. Both are pure so they can be tested without an engine.

import type { Command, Executor, PresetKind, Show } from './types';

export type ObjectKind = 'fixture' | 'group' | 'preset' | 'sequence' | 'cue' | 'executor' | 'page';
export type Verb =
  | 'store' | 'delete' | 'label' | 'assign' | 'go' | 'goback' | 'off' | 'pause' | 'goto'
  | 'clear' | 'oops';

/** One number or a range; `sign` -1 removes from a selection. */
export interface Span { from: string; to?: string; sign: 1 | -1 }
export interface ObjRef { kind: ObjectKind; spans: Span[] }
export type AtValue = { level: number } | { preset: number };

export interface Parsed {
  verb?: Verb;
  objects: ObjRef[];
  at?: AtValue;
  /** Second object after At, for `Assign Sequence 3 At Executor 5`. */
  atObject?: ObjRef;
  label?: string;
  options: string[];
}

// Words the operator may type, with MA3's usual short forms.
const WORDS: Record<string, { obj?: ObjectKind; verb?: Verb; word?: string }> = {};
const add = (names: string[], v: { obj?: ObjectKind; verb?: Verb; word?: string }) =>
  names.forEach((n) => (WORDS[n] = v));
add(['fixture', 'fix', 'fi', 'f'], { obj: 'fixture' });
add(['group', 'gro', 'gr', 'g'], { obj: 'group' });
add(['preset', 'pre', 'pr', 'p'], { obj: 'preset' });
add(['sequence', 'sequ', 'seq', 'sq'], { obj: 'sequence' });
add(['cue', 'cu', 'c'], { obj: 'cue' });
add(['executor', 'exec', 'exe', 'ex', 'e'], { obj: 'executor' });
add(['page', 'pag', 'pa'], { obj: 'page' });
add(['store', 'sto', 'st'], { verb: 'store' });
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
  const num = (t: string | undefined) => t !== undefined && /^\d+(\.\d+)?$/.test(t);

  while (i < toks.length) {
    const raw = toks[i];
    const t = raw.toLowerCase();
    if (raw.startsWith('"')) { p.label = raw.slice(1); i++; continue; }
    if (t.startsWith('/')) { p.options.push(t.slice(1)); i++; continue; }
    const w = WORDS[t];
    if (w?.verb) {
      if (p.verb || p.objects.length) throw new Error(`"${raw}" must come first`);
      p.verb = w.verb; i++; continue;
    }
    if (w?.obj) {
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
      continue;
    }
    if (w?.word === 'full' || w?.word === 'zero') {
      p.at = { level: w.word === 'full' ? 100 : 0 }; afterAt = true; i++; continue;
    }
    if (w?.word === '+' || w?.word === '-') { pendingSign = w.word === '+' ? 1 : -1; i++; continue; }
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
      pendingSign = 1; i++; continue;
    }
    throw new Error(`unknown word "${raw}"`);
  }

  // `At Preset 5` is a value, not an object.
  if (p.atObject?.kind === 'preset' && p.verb !== 'assign') {
    const id = single(p.atObject);
    p.at = { preset: id };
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

function single(o: ObjRef | undefined): number {
  if (!o || o.spans.length !== 1 || o.spans[0].to) throw new Error(`give one ${o?.kind ?? 'object'} number`);
  return parseFloat(o.spans[0].from);
}

// ------------------------------------------------------------------ plan ----

export interface Context {
  show: Show;
  selection: number[];
  page: number;
  /** Executor the operator selected on screen (target for Store Cue / Go). */
  selectedExecutor: number | null;
  /** Preset kind for Store Preset when no /option says otherwise. */
  presetKind: PresetKind;
}

export interface Plan {
  commands: Command[];
  /** UI-only effects, such as selecting an executor. */
  selectExecutor?: number;
}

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
  const sel = ctx.show.executors.find((e) => e.id === ctx.selectedExecutor);
  const id = execSequence(ctx, sel);
  if (id == null) throw new Error('select an executor first, or add Sequence <n>');
  return id;
}

const PRESET_KINDS: PresetKind[] = ['dimmer', 'color', 'position', 'beam', 'gobo', 'all'];

export function plan(p: Parsed, ctx: Context): Plan {
  const cmds: Command[] = [];
  const first = p.objects[0];
  const obj = (k: ObjectKind) => p.objects.find((o) => o.kind === k);
  const at = () => {
    if (!p.at) return;
    if ('preset' in p.at) cmds.push({ cmd: 'apply_preset', preset: p.at.preset });
    else cmds.push({ cmd: 'set_attribute', attribute: 'Dimmer', value: clamp01(p.at.level / 100) });
  };

  switch (p.verb) {
    case 'clear': return { commands: [{ cmd: 'clear' }] };
    case 'oops': return { commands: [{ cmd: 'oops' }] };

    case 'store': {
      if (!first) throw new Error('Store what? Cue, Sequence, Group, Preset or Executor');
      const mode = p.options.find((o) => ['merge', 'overwrite', 'create'].includes(o));
      switch (first.kind) {
        case 'cue': {
          const sequence = cueSequence(ctx, p);
          return { commands: [{ cmd: 'store_cue', sequence, number: single(first), ...(mode ? { mode } : {}), ...(p.label ? { name: p.label } : {}) }] };
        }
        case 'sequence':
          return { commands: [{ cmd: 'store_cue', sequence: single(first), ...(mode ? { mode } : {}) }] };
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
          const kind = p.options.find((o) => (PRESET_KINDS as string[]).includes(o)) ?? ctx.presetKind;
          return { commands: [{ cmd: 'store_preset', preset: single(first), kind, ...(p.label ? { name: p.label } : {}) }] };
        }
        default: throw new Error(`can't store a ${first.kind}`);
      }
    }

    case 'delete': {
      if (!first) throw new Error('Delete what?');
      const force = p.options.includes('force');
      switch (first.kind) {
        case 'group': case 'preset': case 'sequence':
          return { commands: expand(first).map((id) => ({ cmd: 'edit', op: `delete_${first.kind}`, id, ...(force ? { force } : {}) })) };
        case 'cue':
          return { commands: expand(first).map((n) => ({ cmd: 'edit', op: 'delete_cue', sequence: cueSequence(ctx, p), number: n })) };
        case 'fixture':
          return { commands: [{ cmd: 'edit', op: 'delete_fixtures', ids: expand(first) }] };
        case 'executor':
          return { commands: [{ cmd: 'edit', op: 'clear_slot', ...execRef(ctx, first.spans[0].from) }] };
        default: throw new Error(`can't delete a ${first.kind}`);
      }
    }

    case 'label': {
      if (!first || p.label === undefined) throw new Error('Label <object> <n> "name"');
      if (!['group', 'preset', 'sequence', 'phaser'].includes(first.kind)) throw new Error(`can't label a ${first.kind}`);
      return { commands: [{ cmd: 'edit', op: 'rename', pool: first.kind, id: single(first), name: p.label }] };
    }

    case 'assign': {
      const target = p.atObject ?? p.objects[1];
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

    case 'goto': {
      if (first?.kind !== 'cue') throw new Error('Goto Cue <n>');
      const sequence = cueSequence(ctx, p);
      const seq = ctx.show.sequences.find((s) => s.id === sequence);
      const n = single(first);
      const index = seq?.cues.findIndex((c) => c.number === n) ?? -1;
      if (index < 0) throw new Error(`no cue ${n} in sequence ${sequence}`);
      return { commands: [{ cmd: 'goto', sequence, cue: index }] };
    }
  }

  // No verb: select things, then apply At.
  if (!first) {
    if (p.at) { at(); return { commands: cmds }; }
    return { commands: [] };
  }
  switch (first.kind) {
    case 'fixture': {
      const ids = expand(first);
      const known = new Set(ctx.show.fixtures.map((f) => f.id));
      const missing = ids.filter((id) => !known.has(id));
      if (missing.length === ids.length) throw new Error(`no fixture ${missing.join(', ')}`);
      // Fixtures add to the selection, as on MA3; "-" takes them out again.
      const add = ids.filter((id) => known.has(id));
      const removed = first.spans.filter((s) => s.sign === -1).flatMap((s) => expand({ kind: 'fixture', spans: [{ ...s, sign: 1 }] }));
      const sel = ctx.selection.filter((id) => !removed.includes(id));
      for (const id of add) if (!sel.includes(id)) sel.push(id);
      cmds.push({ cmd: 'select', fixtures: sel });
      break;
    }
    case 'group': {
      const ids = expand(first);
      ids.forEach((g) => { if (!ctx.show.groups.some((x) => x.id === g)) throw new Error(`no group ${g}`); });
      if (ctx.selection.length === 0 && ids.length === 1) {
        // Keeps the group as the selection source, so presets store as recipes.
        cmds.push({ cmd: 'select_group', group: ids[0] });
      } else {
        const sel = [...ctx.selection];
        for (const g of ids) for (const f of ctx.show.groups.find((x) => x.id === g)!.fixtures) if (!sel.includes(f)) sel.push(f);
        cmds.push({ cmd: 'select', fixtures: sel });
      }
      break;
    }
    case 'preset':
      cmds.push({ cmd: 'apply_preset', preset: single(first) });
      break;
    case 'executor': {
      const e = findExecutor(ctx, first.spans[0].from);
      if (!e) throw new Error(`executor ${first.spans[0].from} is empty`);
      return { commands: [], selectExecutor: e.id };
    }
    case 'page':
      return { commands: [{ cmd: 'page', page: single(first) }] };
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
