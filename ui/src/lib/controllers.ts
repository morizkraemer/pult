// Controllers (Menu > Controllers, canvas "Pult · Channel strips"): a
// drawing of a hardware controller (knobs, faders, keys, pads on a grid),
// cut into sections. Strips are found from the columns: each column of a
// strips section is one strip and plays one executor (1.1, 1.2 …); each
// row of the section either plays that strip's executor (a knob as a
// second function: Speed, Rate or its master; keys as its keys 1-4) or
// its own row of executors (MA3 style: knobs 1.11-1.18 over faders
// 1.1-1.8). Knob banks, pad grids and extras are the controls that are not
// in a strip. The layout writes the hardware bindings (input_surface), and
// the Playbacks window draws the strips in the controller's order.
//
// Kept in the show's ui map (`controllers`), so it is saved with the show.
// Pure data and functions, no Svelte, so it can be tested.

import type { Binding, InputControl, InputMode, InputTarget, Show } from './types';

export type CtlKind = 'knob' | 'fader' | 'key' | 'pad' | 'encoder';
export interface Ctl {
  id: string;
  kind: CtlKind;
  /** Cell on the controller grid (0-based). */
  x: number; y: number;
  /** The hardware message, once learned (or from a built-in controller). */
  control?: InputControl;
  mode?: InputMode;
  name?: string;
}
export type KnobFn = 'speed' | 'rate' | 'master';
/** What one row of a strips section plays. */
export type RowPlay =
  | { plays: 'strip'; func?: KnobFn; key?: number }
  | { plays: 'own'; first: number };
/** What an extra control plays: a fixed target, or `key:<label>`, `enc:<n>`, `page:<n>`, `ring:<cols>:<rows>`, `fader:<slot>`, `exec:<slot>:<key>`. */
export type ExtraPlay = string;
export type SectionKind = 'strips' | 'bank' | 'pads' | 'extras';
export interface Section {
  id: string;
  kind: SectionKind;
  name: string;
  ctls: string[];
  /** strips: first executor; bank / pads: first executor or encoder. */
  first?: number;
  /** strips: per row (by y), what it plays. */
  rows?: Record<string, RowPlay>;
  /** bank: executors (knob = fader, push = key), encoder bar or the focused value. pads: ring or button executors. */
  plays?: 'exec' | 'encoders' | 'focus' | 'ring';
  /** extras: per control id. */
  extras?: Record<string, ExtraPlay>;
}
export interface Controller {
  id: string;
  name: string;
  /** Device name as the input list shows it (bindings need it); empty = screen only. */
  device: string;
  ctls: Ctl[];
  sections: Section[];
}

/** Section colours, by section order (shown in the editor and on RGB pads). */
export const PALETTE = ['#3d9a5c', '#9b6bd6', '#d39b2a', '#4a8fd8', '#c8566b', '#3aa6a0'];
export const sectionColor = (c: Controller, s: Section) => PALETTE[Math.max(0, c.sections.indexOf(s)) % PALETTE.length];
const rgbOf = (h: string): [number, number, number] => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16)) as [number, number, number];

export const KNOB_FNS: { id: KnobFn; label: string; short: string }[] = [
  { id: 'speed', label: 'Speed of the sequence', short: 'SPEED' },
  { id: 'rate', label: 'Rate of the sequence', short: 'RATE' },
  { id: 'master', label: 'Master (the fader level)', short: 'MASTER' },
];

/** The show's controllers. */
export function readControllers(show: Show | null | undefined): Controller[] {
  const v = show?.ui?.controllers;
  if (!Array.isArray(v)) return [];
  return v.filter((c): c is Controller => !!c && typeof c === 'object' && typeof c.id === 'string' && Array.isArray(c.ctls) && Array.isArray(c.sections));
}

let n = 0;
export const newId = (p: string) => `${p}${Date.now().toString(36)}${(n++).toString(36)}`;

// ---------------------------------------------------------------- strips ----

export interface StripRow { y: number; kind: CtlKind; play: RowPlay }
export interface Strip { index: number; x: number; slot: number; ctls: Ctl[] }
export interface StripsView {
  section: Section;
  rows: StripRow[];
  strips: Strip[];
}

const byPos = (a: Ctl, b: Ctl) => a.y - b.y || a.x - b.x;

/** Rows of a strips section: one per distinct y, top to bottom. */
export function stripRows(c: Controller, s: Section): StripRow[] {
  const ctls = c.ctls.filter((k) => s.ctls.includes(k.id));
  const ys = [...new Set(ctls.map((k) => k.y))].sort((a, b) => a - b);
  let keyN = 0;
  return ys.map((y) => {
    const kind = ctls.find((k) => k.y === y)!.kind;
    const play = s.rows?.[String(y)] ?? defaultRowPlay(kind, kind === 'key' || kind === 'pad' ? keyN : 0);
    if ((kind === 'key' || kind === 'pad') && play.plays === 'strip') keyN++;
    return { y, kind, play };
  });
}

function defaultRowPlay(kind: CtlKind, keyIndex: number): RowPlay {
  if (kind === 'knob' || kind === 'encoder') return { plays: 'strip', func: 'speed' };
  if (kind === 'key' || kind === 'pad') return { plays: 'strip', key: Math.min(3, keyIndex) };
  return { plays: 'strip' };
}

/** The strips of a strips section: one per column, left to right. */
export function stripsOf(c: Controller, s: Section): StripsView {
  const ctls = c.ctls.filter((k) => s.ctls.includes(k.id));
  const xs = [...new Set(ctls.map((k) => k.x))].sort((a, b) => a - b);
  const first = s.first ?? 1;
  return {
    section: s,
    rows: stripRows(c, s),
    strips: xs.map((x, i) => ({ index: i, x, slot: first + i, ctls: ctls.filter((k) => k.x === x).sort(byPos) })),
  };
}

/** Bank / pads controls in order, row by row, with their grid place. */
export function gridOf(c: Controller, s: Section): { ctl: Ctl; row: number; col: number; n: number }[] {
  const ctls = c.ctls.filter((k) => s.ctls.includes(k.id)).sort(byPos);
  const ys = [...new Set(ctls.map((k) => k.y))].sort((a, b) => a - b);
  const xs = [...new Set(ctls.map((k) => k.x))].sort((a, b) => a - b);
  return ctls.map((ctl, n) => ({ ctl, row: ys.indexOf(ctl.y), col: xs.indexOf(ctl.x), n }));
}

/**
 * Finds strips: controls in no section, in columns that hold a fader or a
 * knob together with something else, become one strips section; pads in no
 * section become a pad grid; the rest become extras.
 */
export function findSections(c: Controller): Section[] {
  const used = new Set(c.sections.flatMap((s) => s.ctls));
  const free = c.ctls.filter((k) => !used.has(k.id));
  const out: Section[] = [];
  const cols = new Map<number, Ctl[]>();
  for (const k of free) if (k.kind !== 'pad') cols.set(k.x, [...(cols.get(k.x) ?? []), k]);
  const stripCols = [...cols.entries()].filter(([, ks]) => ks.length >= 2 && ks.some((k) => k.kind === 'fader' || k.kind === 'knob'));
  if (stripCols.length >= 2) {
    const ids = stripCols.flatMap(([, ks]) => ks.map((k) => k.id));
    out.push({ id: newId('s'), kind: 'strips', name: 'Strips', ctls: ids, first: nextFreeFirst(c) });
  }
  const inStrips = new Set(out.flatMap((s) => s.ctls));
  const pads = free.filter((k) => k.kind === 'pad');
  if (pads.length) out.push({ id: newId('s'), kind: 'pads', name: 'Pads', ctls: pads.map((k) => k.id), plays: 'ring' });
  const rest = free.filter((k) => !inStrips.has(k.id) && k.kind !== 'pad');
  if (rest.length) out.push({ id: newId('s'), kind: 'extras', name: 'Extras', ctls: rest.map((k) => k.id), extras: {} });
  return out;
}

/** First executor after the strips already in use (1 if none). */
function nextFreeFirst(c: Controller): number {
  let top = 0;
  for (const s of c.sections) if (s.kind === 'strips') top = Math.max(top, (s.first ?? 1) + stripsOf(c, s).strips.length - 1);
  return top + 1;
}

// -------------------------------------------------------------- bindings ----

/** Pad / key / bank executors step this far per row (the button grid width). */
export function bindingsFor(c: Controller, grid = 8): Binding[] {
  if (!c.device) return [];
  const out: Binding[] = [];
  let color: [number, number, number] | undefined;
  const add = (k: Ctl, target: InputTarget | null) => {
    if (!k.control || !target) return;
    const mode = k.mode && k.mode !== 'auto' ? k.mode : undefined;
    out.push({ device: c.device, control: k.control, target, ...(mode ? { mode } : {}), name: k.name || ctlName(c, k), ...(color ? { color } : {}) });
  };
  for (const s of c.sections) {
    color = rgbOf(sectionColor(c, s));
    if (s.kind === 'strips') {
      const v = stripsOf(c, s);
      for (const st of v.strips) {
        for (const k of st.ctls) {
          const row = v.rows.find((r) => r.y === k.y);
          if (!row) continue;
          add(k, stripTarget(k.kind, row.play, st));
        }
      }
    } else if (s.kind === 'bank') {
      const first = s.first ?? 1;
      for (const g of gridOf(c, s)) {
        const turn = g.ctl.kind === 'knob' || g.ctl.kind === 'encoder' || g.ctl.kind === 'fader';
        if (s.plays === 'encoders') add(g.ctl, turn ? { kind: 'encoder', index: Math.min(6, first + g.n) } : null);
        else if (s.plays === 'focus') add(g.ctl, turn ? { kind: 'encoder', index: 0 } : null);
        else add(g.ctl, turn ? { kind: 'executor_fader', slot: first + g.n } : { kind: 'executor_key', slot: first + g.n, key: 0 });
      }
    } else if (s.kind === 'pads') {
      const first = s.first ?? 101;
      const cells = gridOf(c, s);
      const cols = Math.max(1, ...cells.map((g) => g.col + 1));
      for (const g of cells) {
        if (s.plays === 'exec') add(g.ctl, { kind: 'executor_key', slot: first + g.row * grid + g.col, key: 0 });
        else add(g.ctl, { kind: 'ring_pad', index: g.row * cols + g.col });
      }
    } else {
      for (const id of s.ctls) {
        const k = c.ctls.find((x) => x.id === id);
        if (k) add(k, extraTarget(s.extras?.[id] ?? 'none'));
      }
    }
  }
  return out;
}

function stripTarget(kind: CtlKind, play: RowPlay, st: Strip): InputTarget | null {
  const turn = kind === 'knob' || kind === 'encoder' || kind === 'fader';
  if (play.plays === 'own') {
    const slot = play.first + st.index;
    return turn ? { kind: 'executor_fader', slot } : { kind: 'executor_key', slot, key: 0 };
  }
  if (kind === 'fader') return { kind: 'executor_fader', slot: st.slot };
  if (turn) {
    const f = play.func ?? 'speed';
    return f === 'master' ? { kind: 'executor_fader', slot: st.slot } : { kind: 'executor_knob', slot: st.slot, func: f };
  }
  return { kind: 'executor_key', slot: st.slot, key: play.key ?? 0 };
}

export function extraTarget(p: ExtraPlay): InputTarget | null {
  const [k, a, b] = p.split(':');
  switch (k) {
    case 'none': return null;
    case 'focus': return { kind: 'encoder', index: 0 };
    case 'cursor': return { kind: 'encoder', index: 9 };
    case 'enc': return { kind: 'encoder', index: Number(a) };
    case 'key': return { kind: 'key', key: p.slice(4) };
    case 'page': return { kind: 'page', page: Number(a) };
    case 'ring': return { kind: 'ring_move', cols: Number(a), rows: Number(b) };
    case 'fader': return { kind: 'executor_fader', slot: Number(a) };
    case 'exec': return { kind: 'executor_key', slot: Number(a), key: Number(b) };
    case 'page_prev': case 'page_next': case 'grand_master': case 'blackout': case 'pads_mode': return { kind: k };
    default: return null;
  }
}

/** Everything an extra control can play. `turn`: knobs, encoders, faders; else keys and pads.
 * `keys`: the command key labels (lib/commandKeys). */
export function extraPlays(turn: boolean, keys: string[]): { id: ExtraPlay; label: string }[] {
  const none = { id: 'none', label: 'Nothing' };
  if (turn) return [
    none, { id: 'grand_master', label: 'Grand master' }, { id: 'focus', label: 'Focused value (the value tapped last)' },
    { id: 'cursor', label: 'List cursor (list or pool used last)' },
    ...[1, 2, 3, 4, 5, 6].map((n) => ({ id: `enc:${n}`, label: `Encoder ${n} (encoder bar)` })),
    ...Array.from({ length: 30 }, (_, i) => ({ id: `fader:${i + 1}`, label: `Executor ${i + 1} fader` })),
  ];
  return [
    none, { id: 'page_prev', label: 'Page −' }, { id: 'page_next', label: 'Page +' },
    ...[1, 2, 3, 4, 5, 6, 7, 8].map((n) => ({ id: `page:${n}`, label: `Page ${n}` })),
    { id: 'blackout', label: 'Blackout' }, { id: 'pads_mode', label: 'Pads mode (ring)' },
    ...([[0, -1, '▲ 1 row'], [0, 1, '▼ 1 row'], [-1, 0, '◀ 1 column'], [1, 0, '▶ 1 column'], [0, -4, '▲ 4 rows'], [0, 4, '▼ 4 rows']] as const)
      .map(([c, r, l]) => ({ id: `ring:${c}:${r}`, label: `Ring ${l}` })),
    ...keys.map((k) => ({ id: `key:${k}`, label: `Key ${k}` })),
    ...Array.from({ length: 30 }, (_, i) => [0, 1, 2, 3].map((k) => ({ id: `exec:${i + 1}:${k}`, label: `Executor ${i + 1} key ${k + 1}` }))).flat(),
  ];
}

export function ctlName(c: Controller, k: Ctl): string {
  const same = c.ctls.filter((x) => x.kind === k.kind).sort(byPos);
  const i = same.findIndex((x) => x.id === k.id) + 1;
  return `${k.kind[0].toUpperCase()}${k.kind.slice(1)} ${i}`;
}

/** A control as a string key (field order independent). */
export function controlKey(device: string, ct: InputControl): string {
  const c = ct as Record<string, unknown>;
  return [device, c.type, c.channel ?? '', c.number ?? '', c.index ?? '', c.universe ?? ''].join('|');
}

export function controlLabel(ct: InputControl | undefined): string {
  if (!ct) return '';
  switch (ct.type) {
    case 'cc': return `CC ${ct.number}${ct.channel !== 1 ? ` ch${ct.channel}` : ''}`;
    case 'note': return `N ${ct.number}${ct.channel !== 1 ? ` ch${ct.channel}` : ''}`;
    case 'pitch_bend': return `PB ch${ct.channel}`;
    case 'dmx': return `DMX ${ct.universe}.${ct.channel}`;
    case 'button': return `Btn ${ct.index}`;
    case 'axis': return `Axis ${ct.index}`;
  }
}

// ------------------------------------------------------------- templates ----

const cc = (number: number, channel = 1): InputControl => ({ type: 'cc', channel, number });
const note = (number: number, channel = 1): InputControl => ({ type: 'note', channel, number });
const pb = (channel: number): InputControl => ({ type: 'pitch_bend', channel });

interface Draft { ctls: Ctl[]; sections: Section[] }
function draft(): Draft & { put: (kind: CtlKind, x: number, y: number, control?: InputControl, mode?: InputMode, name?: string) => string } {
  const d: Draft = { ctls: [], sections: [] };
  let i = 0;
  return {
    ...d,
    put(kind, x, y, control, mode, name) {
      const id = `c${i++}`;
      d.ctls.push({ id, kind, x, y, ...(control ? { control } : {}), ...(mode ? { mode } : {}), ...(name ? { name } : {}) });
      return id;
    },
    get ctls() { return d.ctls; },
    get sections() { return d.sections; },
  };
}

export interface Template { id: string; name: string; match: string; note: string; make: () => Omit<Controller, 'id' | 'device' | 'name'> }

export const TEMPLATES: Template[] = [
  {
    id: 'f1', name: 'Traktor Kontrol F1', match: 'traktor kontrol f1',
    note: '4 strips: knob = Speed, 3 pad rows = keys 1-3, fader, Stop = key 3. Top buttons = Label, Move, Delete, Update, Store, Clear, Calc (as the F1 default); Shift = pads mode (ring), Browse = focused value.',
    make() {
      const d = draft();
      const k = (x: number, y: number, n: number, name: string) => d.put('key', x, y, note(n), undefined, name);
      const top = [k(0, 0, 16, 'Sync'), k(1, 0, 17, 'Quant'), k(2, 0, 18, 'Capture'), k(0, 1, 19, 'Shift'), k(1, 1, 20, 'Reverse'), k(2, 1, 21, 'Type'), k(3, 1, 22, 'Size'), k(4, 1, 23, 'Browse')];
      const browse = d.put('encoder', 3, 0, cc(1), 'relative_twos', 'Browse encoder');
      const push = k(4, 0, 24, 'Browse push');
      const strip: string[] = [], free: string[] = [];
      for (let i = 0; i < 4; i++) {
        strip.push(d.put('knob', i, 2, pb(1 + i), undefined, `Knob ${i + 1}`));
        for (let r = 0; r < 3; r++) strip.push(d.put('pad', i, 3 + r, note(r * 4 + i), undefined, `Pad ${r * 4 + i + 1}`));
        free.push(d.put('pad', i, 6, note(12 + i), undefined, `Pad ${13 + i}`));
        strip.push(d.put('fader', i, 7, pb(5 + i), undefined, `Fader ${i + 1}`));
        strip.push(d.put('key', i, 8, note(29 + i), undefined, `Stop ${i + 1}`));
      }
      const [sync, quant, capture, shift, , type, size, browseKey] = top;
      return { ctls: d.ctls, sections: [
        { id: 'strips', kind: 'strips', name: 'Strips', ctls: strip, first: 1, rows: { 8: { plays: 'strip', key: 2 } } },
        { id: 'extras', kind: 'extras', name: 'Extras', ctls: [...top, browse, push, ...free], extras: {
          [browse]: 'focus', [push]: 'key:Calc', [shift]: 'pads_mode', [sync]: 'key:Label', [quant]: 'key:Move', [capture]: 'key:Delete',
          [type]: 'key:Update', [size]: 'key:Store', [browseKey]: 'key:Clear' } },
      ] };
    },
  },
  {
    id: 'xtouch', name: 'Behringer X-Touch (MC mode)', match: 'x-touch',
    note: '8 strips: V-Pot = Speed, Rec/Solo/Mute = keys 1-3, motor fader; main fader = Grand master, Fader bank ◀ ▶ = page.',
    make() {
      const d = draft();
      const strip: string[] = [];
      for (let i = 0; i < 8; i++) {
        strip.push(d.put('encoder', i, 0, cc(16 + i), 'relative_signed', `V-Pot ${i + 1}`));
        strip.push(d.put('key', i, 1, note(0 + i), undefined, `Rec ${i + 1}`));
        strip.push(d.put('key', i, 2, note(8 + i), undefined, `Solo ${i + 1}`));
        strip.push(d.put('key', i, 3, note(16 + i), undefined, `Mute ${i + 1}`));
        strip.push(d.put('fader', i, 4, pb(1 + i), undefined, `Fader ${i + 1}`));
      }
      const main = d.put('fader', 9, 4, pb(9), undefined, 'Main fader');
      const left = d.put('key', 9, 1, note(46), undefined, 'Fader bank ◀');
      const right = d.put('key', 9, 2, note(47), undefined, 'Fader bank ▶');
      return { ctls: d.ctls, sections: [
        { id: 'strips', kind: 'strips', name: 'Strips', ctls: strip, first: 1 },
        { id: 'extras', kind: 'extras', name: 'Extras', ctls: [main, left, right], extras: { [main]: 'grand_master', [left]: 'page_prev', [right]: 'page_next' } },
      ] };
    },
  },
  {
    id: 'xtouch-compact', name: 'Behringer X-Touch Compact', match: 'x-touch compact',
    note: 'Layout only: learn the controls (Learn in order). 8 strips (encoder, 3 keys, fader), main fader, a 2 × 4 knob bank on the right.',
    make() {
      const d = draft();
      const strip: string[] = [], bank: string[] = [];
      for (let i = 0; i < 8; i++) {
        strip.push(d.put('encoder', i, 0));
        for (let r = 0; r < 3; r++) strip.push(d.put('key', i, 1 + r));
        strip.push(d.put('fader', i, 4));
      }
      const main = d.put('fader', 8, 4, undefined, undefined, 'Main fader');
      for (let r = 0; r < 4; r++) for (let x = 0; x < 2; x++) bank.push(d.put('encoder', 10 + x, r));
      return { ctls: d.ctls, sections: [
        { id: 'strips', kind: 'strips', name: 'Strips', ctls: strip, first: 1 },
        { id: 'bank', kind: 'bank', name: 'Knob bank', ctls: bank, first: 11, plays: 'exec' },
        { id: 'extras', kind: 'extras', name: 'Extras', ctls: [main], extras: { [main]: 'grand_master' } },
      ] };
    },
  },
  {
    id: 'nano', name: 'Korg nanoKONTROL2', match: 'nanokontrol2',
    note: '8 strips: knob = Speed, S/M/R = keys 1-3, fader. Track ◀ ▶ = page.',
    make() {
      const d = draft();
      const strip: string[] = [];
      for (let i = 0; i < 8; i++) {
        strip.push(d.put('knob', 2 + i, 0, cc(16 + i), undefined, `Knob ${i + 1}`));
        strip.push(d.put('key', 2 + i, 1, cc(32 + i), undefined, `S ${i + 1}`));
        strip.push(d.put('key', 2 + i, 2, cc(48 + i), undefined, `M ${i + 1}`));
        strip.push(d.put('key', 2 + i, 3, cc(64 + i), undefined, `R ${i + 1}`));
        strip.push(d.put('fader', 2 + i, 4, cc(0 + i), undefined, `Fader ${i + 1}`));
      }
      const tl = d.put('key', 0, 0, cc(58), undefined, 'Track ◀');
      const tr = d.put('key', 1, 0, cc(59), undefined, 'Track ▶');
      const play = d.put('key', 0, 3, cc(41), undefined, 'Play');
      const stop = d.put('key', 1, 3, cc(42), undefined, 'Stop');
      return { ctls: d.ctls, sections: [
        { id: 'strips', kind: 'strips', name: 'Strips', ctls: strip, first: 1 },
        { id: 'extras', kind: 'extras', name: 'Extras', ctls: [tl, tr, play, stop], extras: { [tl]: 'page_prev', [tr]: 'page_next', [play]: 'key:Go+', [stop]: 'key:Off' } },
      ] };
    },
  },
  {
    id: 'apc', name: 'Akai APC mini mk2', match: 'apc mini mk2',
    note: '8 × 8 pads = button executors 101 up, 8 strips (track key = key 1, fader), 9th fader = Grand master.',
    make() {
      const d = draft();
      const pads: string[] = [], strip: string[] = [];
      for (let r = 0; r < 8; r++) for (let x = 0; x < 8; x++) pads.push(d.put('pad', x, r, note((7 - r) * 8 + x)));
      for (let i = 0; i < 8; i++) {
        strip.push(d.put('key', i, 8, note(100 + i), undefined, `Track ${i + 1}`));
        strip.push(d.put('fader', i, 9, cc(48 + i), undefined, `Fader ${i + 1}`));
      }
      const gm = d.put('fader', 8, 9, cc(56), undefined, 'Master fader');
      return { ctls: d.ctls, sections: [
        { id: 'pads', kind: 'pads', name: 'Pads', ctls: pads, plays: 'exec', first: 101 },
        { id: 'strips', kind: 'strips', name: 'Strips', ctls: strip, first: 1 },
        { id: 'extras', kind: 'extras', name: 'Extras', ctls: [gm], extras: { [gm]: 'grand_master' } },
      ] };
    },
  },
  {
    id: 'screen', name: 'Screen only (no hardware)', match: '',
    note: '10 strips of 3 keys + fader, like the Playbacks window today. Add knobs to give each strip Speed or Rate.',
    make() {
      const d = draft();
      const strip: string[] = [];
      for (let i = 0; i < 10; i++) for (let r = 0; r < 4; r++) strip.push(d.put(r < 3 ? 'key' : 'fader', i, r));
      return { ctls: d.ctls, sections: [{ id: 'strips', kind: 'strips', name: 'Strips', ctls: strip, first: 1 }] };
    },
  },
  {
    id: 'empty', name: 'Empty (learn your own)', match: '',
    note: 'Start with nothing: add rows of knobs, faders and keys, learn them, then Find strips.',
    make: () => ({ ctls: [], sections: [] }),
  },
];

export function fromTemplate(t: Template, devices: string[]): Controller {
  const m = t.make();
  const device = t.match ? devices.find((d) => d.toLowerCase().includes(t.match)) ?? '' : '';
  return { id: newId('k'), name: t.name.replace(/ \(.*\)$/, ''), device, ...m };
}

// ------------------------------------------------------- Playbacks model ----

/** One thing drawn in a strip besides the executor itself. */
/** Bank / pad cells drawn in a strip column keep their section, so they read as that section, not as the strip. */
export type CellSection = { name: string; color: string };
export type Cell = (
  | { kind: 'fn'; func: KnobFn }
  | { kind: 'own-knob'; slot: number }
  | { kind: 'own-key'; slot: number }
  /** A key of the strip executor (its key 1-4), where the controller has it. */
  | { kind: 'key'; key: number }
) & { sec?: CellSection };
export interface PlaybackCol {
  /** The strip's executor. */
  slot: number;
  /** Cells above the executor's label (knobs on top), and below its fader. */
  above: Cell[];
  below: Cell[];
  /** Keys of the strip executor its controls play (1-4; 0 = none). */
  keys: number;
}
export interface PlaybackModel {
  cols: PlaybackCol[];
  /** Bank / pad executors that sit in no strip's column: drawn as a block on the side. */
  bank: { slot: number; turn: boolean }[];
  bankCols: number;
  /** Extras (and anything else not in a strip): a column on the side, what each control does. */
  extras: { name: string; play: ExtraPlay }[];
}

/**
 * What the Playbacks window draws for a controller, in its shape: strips
 * left to right; a knob bank or pad grid that sits over the strips (same
 * columns on the hardware) is drawn in those strip columns, above or below
 * the executor as on the hardware; the rest goes in a block on the side.
 */
export function playbackModel(c: Controller): PlaybackModel {
  type Placed = { y: number; cell: Cell };
  const cols: (PlaybackCol & { x: number; faderY: number; cells: Placed[] })[] = [];
  for (const s of c.sections) {
    if (s.kind !== 'strips') continue;
    const v = stripsOf(c, s);
    for (const st of v.strips) {
      const col = { slot: st.slot, above: [] as Cell[], below: [] as Cell[], keys: 0, x: st.x, cells: [] as Placed[],
        faderY: st.ctls.find((k) => k.kind === 'fader')?.y ?? Math.max(...st.ctls.map((k) => k.y)) };
      for (const row of v.rows) {
        const k = st.ctls.find((x) => x.y === row.y);
        if (!k) continue;
        const turn = k.kind === 'knob' || k.kind === 'encoder' || k.kind === 'fader';
        let cell: Cell | null = null;
        if (row.play.plays === 'own') cell = turn ? { kind: 'own-knob', slot: row.play.first + st.index } : { kind: 'own-key', slot: row.play.first + st.index };
        else if (k.kind === 'knob' || k.kind === 'encoder') cell = { kind: 'fn', func: row.play.func ?? 'speed' };
        else if (k.kind === 'key' || k.kind === 'pad') {
          col.keys = Math.max(col.keys, (row.play.key ?? 0) + 1);
          cell = { kind: 'key', key: row.play.key ?? 0 };
        }
        if (cell) col.cells.push({ y: row.y, cell });
      }
      cols.push(col);
    }
  }
  const bank: PlaybackModel['bank'] = [];
  const side: Ctl[] = [];
  for (const s of c.sections) {
    const exec = (s.kind === 'bank' && (s.plays ?? 'exec') === 'exec') || (s.kind === 'pads' && s.plays === 'exec');
    if (!exec) continue;
    const g = gridOf(c, s);
    const first = s.first ?? (s.kind === 'pads' ? 101 : 1);
    for (const x of g) {
      const turn = x.ctl.kind !== 'key' && x.ctl.kind !== 'pad';
      const slot = s.kind === 'pads' ? first + x.row * 8 + x.col : first + x.n;
      const col = cols.find((k) => k.x === x.ctl.x);
      const sec = { name: s.name, color: sectionColor(c, s) };
      if (col) col.cells.push({ y: x.ctl.y, cell: turn ? { kind: 'own-knob', slot, sec } : { kind: 'own-key', slot, sec } });
      else { bank.push({ slot, turn }); side.push(x.ctl); }
    }
  }
  const sideXs = [...new Set(side.map((k) => k.x))];
  const extras: PlaybackModel['extras'] = [];
  for (const s of c.sections) {
    if (s.kind !== 'extras') continue;
    for (const id of s.ctls) {
      const k = c.ctls.find((x) => x.id === id);
      const play = s.extras?.[id] ?? 'none';
      if (k && play !== 'none') extras.push({ name: k.name || ctlName(c, k), play });
    }
  }
  return {
    cols: cols.map(({ x: _x, faderY, cells, ...col }) => {
      cells.sort((a, b) => a.y - b.y);
      return { ...col, above: cells.filter((p) => p.y < faderY).map((p) => p.cell), below: cells.filter((p) => p.y > faderY).map((p) => p.cell) };
    }),
    bank, bankCols: Math.max(0, sideXs.length), extras,
  };
}

/** Label for what an extra plays (Playbacks side column). */
export function extraLabel(p: ExtraPlay): string {
  const [k, a, b] = p.split(':');
  switch (k) {
    case 'key': return p.slice(4);
    case 'enc': return `Encoder ${a}`;
    case 'page': return `Page ${a}`;
    case 'ring': return `Ring ${Number(b) ? (Number(b) < 0 ? '▲' : '▼') : Number(a) < 0 ? '◀' : '▶'}`;
    case 'fader': return `Fader ${a}`;
    case 'exec': return `Exec ${a} key ${Number(b) + 1}`;
    case 'focus': return 'Focused value';
    case 'cursor': return 'List cursor';
    case 'page_prev': return 'Page −';
    case 'page_next': return 'Page +';
    case 'grand_master': return 'Grand master';
    case 'blackout': return 'Blackout';
    case 'pads_mode': return 'Pads mode';
    default: return '';
  }
}

/** The controller a Playbacks window follows ('first', 'none' or an id). */
export function pickController(show: Show | null | undefined, setting: unknown): Controller | null {
  const list = readControllers(show).filter((c) => c.sections.some((s) => s.kind === 'strips'));
  if (setting === 'none') return null;
  return list.find((c) => c.id === setting) ?? list[0] ?? null;
}

/**
 * How the controller plays an executor slot (for its settings): a knob
 * (no fader: the knob does the fader function), a key or pad (one key, no
 * fader), or a strip executor (keys and fader). Null when no controller
 * plays it.
 */
export function hardwareOf(show: Show | null | undefined, slot: number): { kind: 'knob' | 'key' | 'strip'; section: string; controller: string } | null {
  for (const c of readControllers(show)) {
    for (const s of c.sections) {
      if (s.kind === 'strips') {
        const v = stripsOf(c, s);
        for (const st of v.strips) {
          if (st.slot === slot) return { kind: 'strip', section: s.name, controller: c.name };
          for (const r of v.rows) {
            if (r.play.plays !== 'own' || r.play.first + st.index !== slot) continue;
            const turn = r.kind === 'knob' || r.kind === 'encoder' || r.kind === 'fader';
            return { kind: turn ? 'knob' : 'key', section: s.name, controller: c.name };
          }
        }
      } else if ((s.kind === 'bank' && (s.plays ?? 'exec') === 'exec') || (s.kind === 'pads' && s.plays === 'exec')) {
        const first = s.first ?? (s.kind === 'pads' ? 101 : 1);
        for (const g of gridOf(c, s)) {
          const at = s.kind === 'pads' ? first + g.row * 8 + g.col : first + g.n;
          if (at !== slot) continue;
          const turn = g.ctl.kind !== 'key' && g.ctl.kind !== 'pad';
          return { kind: turn ? 'knob' : 'key', section: s.name, controller: c.name };
        }
      }
    }
  }
  return null;
}
