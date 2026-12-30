// Surfaces (Menu > Surfaces, canvas "Pult · Surfaces and executors"):
// a surface is a drawing of a controller (knobs, faders, keys, pads on a
// grid) or a touch-only surface (a button page, a fader bank, a knob row).
// Surfaces define which executors exist: every control group on a surface
// is one executor, MA3 style: a key, a fader with one key, or a knob with
// one key. Surface n has executors n01-n99, numbered in reading order (top
// to bottom, left to right). A fader or knob takes the key right below it
// (else the key right above); `links` regroups by hand. Extras
// (command keys, page, focused value …) are controls that play no
// executor. The hardware bindings are written from it (input_surface), and
// the Playbacks window and the playback bar draw a surface in its shape.
//
// Kept in the show's ui map (`controllers`), so it is saved with the show.
// Pure data and functions, no Svelte, so it can be tested.

import type { Binding, InputControl, InputMode, InputTarget, RingOut, Show } from './types';

/** key and pad are both buttons; pad is only the look (a square pad). */
export type CtlKind = 'knob' | 'fader' | 'key' | 'pad' | 'encoder';
export interface Ctl {
  id: string;
  kind: CtlKind;
  /** Cell on the surface grid (0-based): its top cell. */
  x: number; y: number;
  /** Cells tall (unset = 1): a fader as tall as the column of keys next to it. */
  h?: number;
  /** The hardware message, once learned (or from a built-in controller). */
  control?: InputControl;
  mode?: InputMode;
  name?: string;
  /** Learned travel of a fader / knob (0..1 as the hardware sends it): at or below range[0] = 0, at or above range[1] = full. */
  range?: [number, number];
  /** How its LED ring is reached; unset = Auto (the device profile's). */
  ring?: RingOut;
  /** Encoder bar encoder (1-5) this knob turns while Encoders mode is on, 0 = the select encoder (focused value), -1 = nothing (switched over with its bank, does nothing); unset = stays its executor. */
  enc?: number;
  /** Plays its executor on this page only; unset = the current page. */
  page?: number;
  /** Motor and lights on or off; unset = Auto (the device profile's). */
  feedback?: boolean;
  /** A touch-sensitive fader's touch message (profiles that know theirs need none). */
  touch?: InputControl;
}
/** What an extra control plays: a fixed target, or `key:<label>`, `enc:<n>`, `page:<n>`, `ring:<cols>:<rows>`. */
export type ExtraPlay = string;
/** Only extras sections are used now (older shows had strips, banks and pads; they are ignored). */
export interface Section {
  id: string;
  kind: 'extras' | 'group' | 'strips' | 'bank' | 'pads';
  name: string;
  ctls: string[];
  /** group: its colour (drawing, screen tiles, controller LEDs). */
  color?: string;
  /** extras: per control id. */
  extras?: Record<string, ExtraPlay>;
  /** extras drawn on screen as a button (Playbacks, playback bar); the rest are hardware only. */
  screen?: string[];
}
export interface Controller {
  id: string;
  name: string;
  /** Surface number: its executors are number × 100 + 1 … + 99. */
  number?: number;
  /** Touch only: no hardware, drawn on screen. */
  touch?: boolean;
  /** Device name as the input list shows it (bindings need it); empty = screen only. */
  device: string;
  ctls: Ctl[];
  sections: Section[];
  /** reading: n01, n02 … in reading order. strips: every row of executors starts at a new ten, so a column
   * keeps its last digit (strip 3 = n03, n13, n23 …; up to 10 columns and 9 rows). */
  numbering?: 'reading' | 'strips';
  /** Grouping by hand: key id → the fader / knob it belongs to, or '' = a key on its own. A fader / knob id → '' = no key. */
  links?: Record<string, string>;
}
export type Surface = Controller;

/** Colours: executors, extras. */
export const PALETTE = ['#3d9a5c', '#9b6bd6', '#d39b2a', '#4a8fd8', '#c8566b', '#3aa6a0'];
export const EXEC_COLOR = PALETTE[0];
export const EXTRA_COLOR = PALETTE[1];
/** Group colours, in the order new groups take them. None is near the
 * executor green or the extras purple, and each group gets its own. */
export const GROUP_COLORS = ['#e0a030', '#4a9fe8', '#e05a8a', '#40c8d8', '#e8e050', '#f07040', '#ffffff', '#b06030'];
/** Groups: controls that belong together (a knob row, a button page, the faders), each one colour. */
export const groupsOf = (c: Controller) => c.sections.filter((s) => s.kind === 'group');
export const groupOf = (c: Controller, id: string) => groupsOf(c).find((s) => s.ctls.includes(id));
/** An executor's group: its fader / knob's group, else its key's. */
export const execGroup = (c: Controller, e: { main?: Ctl; key?: Ctl }) =>
  (e.main && groupOf(c, e.main.id)) || (e.key && groupOf(c, e.key.id)) || undefined;
/** The first colour no group uses (null: all 8 taken). */
export const nextGroupColor = (c: Controller, after?: string): string | null => {
  const used = new Set(groupsOf(c).map((g) => g.color));
  const from = after ? GROUP_COLORS.indexOf(after) + 1 : 0;
  for (let i = 0; i < GROUP_COLORS.length; i++) {
    const x = GROUP_COLORS[(from + i) % GROUP_COLORS.length];
    if (!used.has(x)) return x;
  }
  return null;
};
const rgbOf = (h: string): [number, number, number] => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16)) as [number, number, number];

/** The show's surfaces, by number. */
export function readControllers(show: Show | null | undefined): Controller[] {
  const v = show?.ui?.controllers;
  if (!Array.isArray(v)) return [];
  return v.filter((c): c is Controller => !!c && typeof c === 'object' && typeof c.id === 'string' && Array.isArray(c.ctls) && Array.isArray(c.sections))
    .map((c, i) => ({ ...c, number: c.number ?? i + 1 }))
    .sort((a, b) => a.number! - b.number!);
}
export const readSurfaces = readControllers;
/** The device Menu > Input devices was tapped on: Surfaces opens with its surface. */
export const openDevice: { name: string | null } = { name: null };

let n = 0;
export const newId = (p: string) => `${p}${Date.now().toString(36)}${(n++).toString(36)}`;

/** Next free surface number. */
export const nextNumber = (list: Controller[]) => {
  const used = new Set(list.map((c) => c.number));
  let k = 1;
  while (used.has(k)) k++;
  return k;
};

// ------------------------------------------------------------ executors ----

export type ExecKind = 'key' | 'fader' | 'knob';
export interface SurfaceExec {
  slot: number;
  /** 1-99 on the surface. */
  n: number;
  kind: ExecKind;
  /** The fader or knob (none for a key executor). */
  main?: Ctl;
  key?: Ctl;
}

const byPos = (a: Ctl, b: Ctl) => a.y - b.y || a.x - b.x;
/** Cells a control is tall, and its bottom cell. */
export const heightOf = (k: Ctl) => Math.max(1, Math.round(k.h ?? 1));
export const bottomOf = (k: Ctl) => k.y + heightOf(k) - 1;
/** Does control k cover cell (x, y)? */
export const covers = (k: Ctl, x: number, y: number) => k.x === x && y >= k.y && y <= bottomOf(k);
/** Tallest a control can be made (cells). */
export const MAX_HEIGHT = 8;
export const isTurn = (k: CtlKind) => k === 'fader' || k === 'knob' || k === 'encoder';
export const extraIds = (c: Controller) => new Set(c.sections.filter((s) => s.kind === 'extras').flatMap((s) => s.ctls));
export const firstSlot = (c: Controller) => (c.number ?? 1) * 100 + 1;

/**
 * The executors of a surface: each fader / knob with its key (the key
 * right below, else the key right above; or as `links` says),
 * and every other key or pad on its own. Numbered in reading order of
 * their fader / knob (or key), at most 99.
 */
export function surfaceExecs(c: Controller): SurfaceExec[] {
  const extras = extraIds(c);
  const ctls = c.ctls.filter((k) => !extras.has(k.id));
  const links = c.links ?? {};
  const mains = ctls.filter((k) => isTurn(k.kind)).sort(byPos);
  const keys = ctls.filter((k) => !isTurn(k.kind));
  const keyOf = new Map<string, Ctl>();
  const used = new Set<string>();
  const alone = (id: string) => links[id] === '';
  for (const k of keys) {
    const m = links[k.id] ? mains.find((x) => x.id === links[k.id]) : undefined;
    if (m && !keyOf.has(m.id) && !alone(m.id)) { keyOf.set(m.id, k); used.add(k.id); }
  }
  const free = (x: number, test: (k: Ctl) => boolean) => keys.find((k) => k.x === x && test(k) && !used.has(k.id) && !alone(k.id) && !links[k.id]);
  // Right below a (maybe tall) fader / knob, else right above it.
  const grab = (m: Ctl, below: boolean) => {
    if (keyOf.has(m.id) || alone(m.id)) return;
    const k = free(m.x, below ? (k) => k.y === bottomOf(m) + 1 : (k) => bottomOf(k) === m.y - 1);
    if (k) { keyOf.set(m.id, k); used.add(k.id); }
  };
  for (const m of mains) grab(m, true);
  for (const m of mains) grab(m, false);
  const units = [
    ...mains.map((m) => ({ at: m, main: m as Ctl | undefined, key: keyOf.get(m.id) })),
    ...keys.filter((k) => !used.has(k.id)).map((k) => ({ at: k, main: undefined as Ctl | undefined, key: k as Ctl | undefined })),
  ].sort((a, b) => byPos(a.at, b.at));
  const first = firstSlot(c);
  const kind = (u: (typeof units)[number]): ExecKind => (!u.main ? 'key' : u.main.kind === 'fader' ? 'fader' : 'knob');
  if (c.numbering === 'strips') {
    const ys = [...new Set(units.map((u) => u.at.y))].sort((a, b) => a - b);
    const xs = [...new Set(units.map((u) => u.at.x))].sort((a, b) => a - b);
    return units.flatMap((u) => {
      const col = xs.indexOf(u.at.x), n = ys.indexOf(u.at.y) * 10 + col + 1;
      return col < 10 && n <= 99 ? [{ slot: first - 1 + n, n, main: u.main, key: u.key, kind: kind(u) }] : [];
    });
  }
  return units.slice(0, 99).map((u, i) => ({ slot: first + i, n: i + 1, main: u.main, key: u.key, kind: kind(u) }));
}

/** The surface (and its executor) that has executor `slot`. */
export function surfaceOf(show: Show | null | undefined, slot: number): { surface: Controller; exec: SurfaceExec } | null {
  const c = readControllers(show).find((x) => x.number === Math.floor(slot / 100));
  const exec = c ? surfaceExecs(c).find((e) => e.slot === slot) : undefined;
  return c && exec ? { surface: c, exec } : null;
}

/** Every executor slot that exists (is on a surface). */
export function allSlots(show: Show | null | undefined): Set<number> {
  return new Set(readControllers(show).flatMap((c) => surfaceExecs(c).map((e) => e.slot)));
}

/** The surface a Playbacks window or a playback bar shows: by id; '' = none
 * (a new window asks); unset (windows from before surfaces) or 'first' = the
 * Faders surface, else the first with a fader, else the first. */
export function pickSurface(show: Show | null | undefined, id: unknown): Controller | null {
  const list = readControllers(show);
  if (id === '' || id === 'none') return null;
  const byId = typeof id === 'string' ? list.find((c) => c.id === id) : undefined;
  if (byId) return byId;
  if (id !== undefined && id !== null && id !== 'first') return null;
  return list.find((c) => c.id === 'faders') ?? list.find((c) => c.ctls.some((k) => k.kind === 'fader')) ?? list[0] ?? null;
}

/** Rows and columns a surface is drawn in: distinct x and y, with what each row holds. */
export interface SurfaceGrid {
  xs: number[];
  ys: number[];
  /** Per row: fader > knob > key, for its height. */
  rowKind: ExecKind[];
  /** Per row: the height (px) it needs for its controls; a control taller than one row shares its need over its rows. */
  rowPx: number[];
  execs: (SurfaceExec & { col: number; row: number; cols: number; rows: number })[];
  extras: { ctl: Ctl; play: ExtraPlay; col: number; row: number }[];
}
/** Height (px) a row needs for its controls to show whole: a fader with its
 * label and key, a knob tile with its key, a key with a two-row label. */
export const CONTROL_ROW_PX: Record<ExecKind, number> = { fader: 150, knob: 72, key: 44 };
/** Height a surface needs to show as controls (faders, knobs, keys); shorter shows as labels. */
export function controlsNeed(g: SurfaceGrid): number {
  return g.rowPx.reduce((n, k) => n + k, 6) + 4 * Math.max(0, g.rowPx.length - 1);
}
/** The display a surface really gets: Controls (or Auto) falls back to Labels when it doesn't fit, so nothing is cut off. */
export function fitDisplay(want: unknown, g: SurfaceGrid | null, h: number): 'controls' | 'labels' | 'info' {
  if (want === 'labels' || want === 'info') return want;
  return g && h > 0 && h < controlsNeed(g) ? 'labels' : 'controls';
}
export function surfaceGrid(c: Controller): SurfaceGrid {
  const extras = extraIds(c);
  const secs = c.sections.filter((s) => s.kind === 'extras');
  const plays = Object.assign({}, ...secs.map((s) => s.extras ?? {})) as Record<string, ExtraPlay>;
  const onScreen = new Set(secs.flatMap((s) => s.screen ?? []));
  // Extras show only when set to (a button on screen); rows and columns come from what is shown.
  const shown = c.ctls.filter((k) => !extras.has(k.id) || (onScreen.has(k.id) && (plays[k.id] ?? 'none') !== 'none'));
  const xs = [...new Set(shown.map((k) => k.x))].sort((a, b) => a - b);
  // Every cell a tall control covers is a row, so the keys beside it line up with it.
  const ys = [...new Set(shown.flatMap((k) => Array.from({ length: heightOf(k) }, (_, i) => k.y + i)))].sort((a, b) => a - b);
  const kindOf = (k: Ctl): ExecKind => (k.kind === 'fader' ? 'fader' : k.kind === 'knob' || k.kind === 'encoder' ? 'knob' : 'key');
  const rank = { fader: 0, knob: 1, key: 2 };
  const rowKind = ys.map((y): ExecKind => shown.filter((k) => covers(k, k.x, y)).map(kindOf).sort((a, b) => rank[a] - rank[b])[0] ?? 'key');
  // A row needs the most any control on it needs; a tall control spreads its need over the rows it covers.
  const rowPx = ys.map((y) => Math.max(CONTROL_ROW_PX.key, ...shown.filter((k) => covers(k, k.x, y)).map((k) => {
    const rows = ys.filter((r) => covers(k, k.x, r)).length;
    return Math.ceil(CONTROL_ROW_PX[kindOf(k)] / rows);
  })));
  return {
    xs, ys, rowKind, rowPx,
    execs: surfaceExecs(c).map((e) => {
      const ks = [e.main, e.key].filter((k): k is Ctl => !!k);
      const cs = ks.map((k) => xs.indexOf(k.x)), top = ks.map((k) => ys.indexOf(k.y)), bot = ks.map((k) => ys.indexOf(bottomOf(k)));
      return { ...e, col: Math.min(...cs), row: Math.min(...top), cols: Math.max(...cs) - Math.min(...cs) + 1, rows: Math.max(...bot) - Math.min(...top) + 1 };
    }),
    extras: shown.filter((k) => extras.has(k.id)).map((k) => ({ ctl: k, play: plays[k.id] ?? 'none', col: xs.indexOf(k.x), row: ys.indexOf(k.y) })),
  };
}

// --------------------------------------------------------------- range ----

/** Margin over what Learn saw at each end: a fader that jitters there still
 *  reaches 0 / full. About 1 % of the travel. */
export const RANGE_MARGIN = 0.01;

/** The range Learn keeps from the lowest and highest values seen; `undefined`
 *  when the control already reaches both ends (or nothing useful was seen). */
export function learnedRange(lo: number, hi: number): [number, number] | undefined {
  if (!(hi - lo > 0.2)) return undefined;
  const a = lo <= 0.001 ? 0 : Math.min(1, lo + RANGE_MARGIN);
  const b = hi >= 0.999 ? 1 : Math.max(0, hi - RANGE_MARGIN);
  if (a <= 0 && b >= 1) return undefined;
  return [Math.round(a * 10000) / 10000, Math.round(b * 10000) / 10000];
}

export const rangeText = (r: [number, number] | undefined) => (r ? `${(r[0] * 100).toFixed(1)} – ${(r[1] * 100).toFixed(1)} %` : 'Full');

// -------------------------------------------------------------- bindings ----

export const RING_LABEL: Record<RingOut, string> = { none: 'None', value: 'Value on its CC', mackie: 'Mackie V-Pot' };
/** The ring a device profile gives a control (Auto), as the engine's Profile::ring_out. */
export function autoRing(profile: string | undefined, c: InputControl | undefined): RingOut {
  return profile === 'xtouch' && c?.type === 'cc' && c.channel === 1 && c.number >= 16 && c.number <= 23 ? 'mackie' : 'none';
}

/** The hardware bindings of a surface: faders / knobs = executor fader, keys = executor key, extras = what they play. */
export function bindingsFor(c: Controller): Binding[] {
  if (!c.device || c.touch) return [];
  const out: Binding[] = [];
  const add = (k: Ctl, target: InputTarget | null, color: string, alt?: InputTarget) => {
    if (!k.control || !target) return;
    const mode = k.mode && k.mode !== 'auto' ? k.mode : undefined;
    out.push({ device: c.device, control: k.control, target, ...(mode ? { mode } : {}), ...(!mode && k.range ? { range: k.range } : {}), ...(k.ring ? { ring: k.ring } : {}), ...(k.feedback != null ? { feedback: k.feedback } : {}), ...(k.touch ? { touch: k.touch } : {}), ...(alt ? { alt } : k.enc != null ? { alt: k.enc < 0 ? { kind: 'nothing' } : { kind: 'encoder', index: k.enc } } : {}), name: k.name || ctlName(c, k), color: rgbOf(color) });
  };
  const onPage = (k: Ctl) => (k.page ? { page: k.page } : {});
  for (const e of surfaceExecs(c)) {
    const col = execGroup(c, e)?.color ?? EXEC_COLOR;
    if (e.main) add(e.main, { kind: 'executor_fader', slot: e.slot, ...onPage(e.main) }, col);
    // In Encoders mode a knob's own key (its push) opens that encoder's calculator.
    // The select encoder's push = Calc (the focused value's calculator).
    const enc = e.main?.enc;
    const calc: InputTarget | undefined = enc != null && e.key ? (enc < 0 ? { kind: 'nothing' } : { kind: 'key', key: enc ? `Calc ${enc}` : 'Calc' }) : undefined;
    if (e.key) add(e.key, { kind: 'executor_key', slot: e.slot, key: 0, ...onPage(e.key) }, col, calc);
  }
  for (const s of c.sections) {
    if (s.kind !== 'extras') continue;
    for (const id of s.ctls) {
      const k = c.ctls.find((x) => x.id === id);
      if (k) add(k, extraTarget(s.extras?.[id] ?? 'none'), EXTRA_COLOR);
    }
  }
  return out;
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
    case 'page_prev': case 'page_next': case 'grand_master': case 'blackout': case 'pads_mode': case 'encoders_mode': return { kind: k };
    default: return null;
  }
}

/** Everything an extra control can play. `turn`: knobs, encoders, faders; else keys and pads.
 * `keys`: the command key labels (lib/commandKeys). */
export function extraPlays(turn: boolean, keys: string[]): { id: ExtraPlay; label: string }[] {
  const none = { id: 'none', label: 'Nothing' };
  if (turn) return [
    none, { id: 'grand_master', label: 'Grand master' }, { id: 'focus', label: 'Select encoder (turns the value tapped last)' },
    { id: 'cursor', label: 'List cursor (list or pool used last)' },
    ...[1, 2, 3, 4, 5].map((n) => ({ id: `enc:${n}`, label: `Encoder ${n} (encoder bar)` })),
  ];
  return [
    none, { id: 'page_prev', label: 'Page −' }, { id: 'page_next', label: 'Page +' },
    ...[1, 2, 3, 4, 5, 6, 7, 8].map((n) => ({ id: `page:${n}`, label: `Page ${n}` })),
    { id: 'blackout', label: 'Blackout' }, { id: 'pads_mode', label: 'Pads mode (ring)' },
    { id: 'encoders_mode', label: 'Encoders mode (knobs turn the encoder bar)' },
    ...([[0, -1, '▲ 1 row'], [0, 1, '▼ 1 row'], [-1, 0, '◀ 1 column'], [1, 0, '▶ 1 column'], [0, -4, '▲ 4 rows'], [0, 4, '▼ 4 rows']] as const)
      .map(([c, r, l]) => ({ id: `ring:${c}:${r}`, label: `Ring ${l}` })),
    ...keys.map((k) => ({ id: `key:${k}`, label: `Key ${k}` })),
  ];
}

/** Label for what an extra plays (drawn on the surface). */
export function extraLabel(p: ExtraPlay): string {
  const [k, a, b] = p.split(':');
  switch (k) {
    case 'key': return p.slice(4);
    case 'enc': return `Encoder ${a}`;
    case 'page': return `Page ${a}`;
    case 'ring': return `Ring ${Number(b) ? (Number(b) < 0 ? '▲' : '▼') : Number(a) < 0 ? '◀' : '▶'}`;
    case 'focus': return 'Select encoder';
    case 'cursor': return 'List cursor';
    case 'page_prev': return 'Page −';
    case 'page_next': return 'Page +';
    case 'grand_master': return 'Grand master';
    case 'blackout': return 'Blackout';
    case 'pads_mode': return 'Pads mode';
    case 'encoders_mode': return 'Encoders';
    default: return '';
  }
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

function draft() {
  const ctls: Ctl[] = [];
  let i = 0;
  return {
    ctls,
    put(kind: CtlKind, x: number, y: number, control?: InputControl, mode?: InputMode, name?: string) {
      const id = `c${i++}`;
      ctls.push({ id, kind, x, y, ...(control ? { control } : {}), ...(mode ? { mode } : {}), ...(name ? { name } : {}) });
      return id;
    },
  };
}
const extrasOf = (ctls: string[], extras: Record<string, ExtraPlay>): Section[] =>
  ctls.length ? [{ id: 'extras', kind: 'extras', name: 'Extras', ctls, extras }] : [];

export interface Template {
  id: string; name: string; match: string; note: string; touch?: boolean;
  make: () => Pick<Controller, 'ctls' | 'sections'>;
}

export const TEMPLATES: Template[] = [
  {
    id: 'buttons', name: 'Button page', match: '', touch: true,
    note: 'Touch only: 8 × 4 keys, one executor each (MA3 button executors).',
    make() {
      const d = draft();
      for (let y = 0; y < 4; y++) for (let x = 0; x < 8; x++) d.put('key', x, y);
      return { ctls: d.ctls, sections: [] };
    },
  },
  {
    id: 'faders', name: 'Fader bank', match: '', touch: true,
    note: 'Touch only: 10 faders, each with one key under it.',
    make() {
      const d = draft();
      for (let x = 0; x < 10; x++) { d.put('fader', x, 0); d.put('key', x, 1); }
      return { ctls: d.ctls, sections: [] };
    },
  },
  {
    id: 'knobs', name: 'Knob row', match: '', touch: true,
    note: 'Touch only: 8 knobs, each with one key under it (Speed masters, Rate, small faders).',
    make() {
      const d = draft();
      for (let x = 0; x < 8; x++) { d.put('knob', x, 0); d.put('key', x, 1); }
      return { ctls: d.ctls, sections: [] };
    },
  },
  {
    id: 'f1', name: 'Traktor Kontrol F1', match: 'traktor kontrol f1',
    note: '4 knobs with the pad under them, 12 pads, 4 faders with the Stop button under them: 20 executors. Top buttons = Label, Move, Delete, Update, Store, Clear, Calc; Shift = pads mode (ring), Browse = focused value.',
    make() {
      const d = draft();
      const k = (x: number, y: number, n: number, name: string) => d.put('key', x, y, note(n), undefined, name);
      const top = [k(0, 0, 16, 'Sync'), k(1, 0, 17, 'Quant'), k(2, 0, 18, 'Capture'), k(0, 1, 19, 'Shift'), k(1, 1, 20, 'Reverse'), k(2, 1, 21, 'Type'), k(3, 1, 22, 'Size'), k(4, 1, 23, 'Browse')];
      const browse = d.put('encoder', 3, 0, cc(1), 'relative_twos', 'Browse encoder');
      const push = k(4, 0, 24, 'Browse push');
      // Groups: knobs with the top pads, the middle pads as a button page, the bottom pads with the faders.
      const knobs: string[] = [], page: string[] = [], faders: string[] = [];
      for (let i = 0; i < 4; i++) {
        knobs.push(d.put('knob', i, 2, pb(1 + i), undefined, `Knob ${i + 1}`));
        for (let r = 0; r < 4; r++) (r === 0 ? knobs : r === 3 ? faders : page).push(d.put('pad', i, 3 + r, note(r * 4 + i), undefined, `Pad ${r * 4 + i + 1}`));
        faders.push(d.put('fader', i, 7, pb(5 + i), undefined, `Fader ${i + 1}`));
        faders.push(d.put('key', i, 8, note(29 + i), undefined, `Stop ${i + 1}`));
      }
      const [sync, quant, capture, shift, , type, size, browseKey] = top;
      return { ctls: d.ctls, sections: [...extrasOf([...top, browse, push], {
        [browse]: 'focus', [push]: 'key:Calc', [shift]: 'pads_mode', [sync]: 'key:Label', [quant]: 'key:Move', [capture]: 'key:Delete',
        [type]: 'key:Update', [size]: 'key:Store', [browseKey]: 'key:Clear' }),
        { id: 'g-knobs', kind: 'group', name: 'Knobs', ctls: knobs, color: GROUP_COLORS[0] },
        { id: 'g-page', kind: 'group', name: 'Button page', ctls: page, color: GROUP_COLORS[1] },
        { id: 'g-faders', kind: 'group', name: 'Faders', ctls: faders, color: GROUP_COLORS[2] }] };
    },
  },
  {
    id: 'xtouch', name: 'Behringer X-Touch (MC mode)', match: 'x-touch',
    note: '8 V-Pots with Rec, 8 Solo keys, 8 motor faders with Mute: 24 executors. Main fader = Grand master, Fader bank ◀ ▶ = page.',
    make() {
      const d = draft();
      for (let i = 0; i < 8; i++) {
        d.put('encoder', i, 0, cc(16 + i), 'relative_signed', `V-Pot ${i + 1}`);
        d.put('key', i, 1, note(0 + i), undefined, `Rec ${i + 1}`);
        d.put('key', i, 2, note(8 + i), undefined, `Solo ${i + 1}`);
        d.put('key', i, 3, note(16 + i), undefined, `Mute ${i + 1}`);
        d.put('fader', i, 4, pb(1 + i), undefined, `Fader ${i + 1}`);
      }
      const main = d.put('fader', 9, 4, pb(9), undefined, 'Main fader');
      const left = d.put('key', 9, 1, note(46), undefined, 'Fader bank ◀');
      const right = d.put('key', 9, 2, note(47), undefined, 'Fader bank ▶');
      return { ctls: d.ctls, sections: extrasOf([main, left, right], { [main]: 'grand_master', [left]: 'page_prev', [right]: 'page_next' }) };
    },
  },
  {
    id: 'xtouch-compact', name: 'Behringer X-Touch Compact', match: 'x-touch compact',
    note: 'Layout only: learn the controls (Learn in order). 8 encoders with a key, 8 keys, 8 faders with a key, an 8-knob bank; main fader.',
    make() {
      const d = draft();
      for (let i = 0; i < 8; i++) {
        d.put('encoder', i, 0);
        for (let r = 0; r < 3; r++) d.put('key', i, 1 + r);
        d.put('fader', i, 4);
      }
      const main = d.put('fader', 8, 4, undefined, undefined, 'Main fader');
      for (let r = 0; r < 4; r++) for (let x = 0; x < 2; x++) d.put('encoder', 10 + x, r);
      return { ctls: d.ctls, sections: extrasOf([main], { [main]: 'grand_master' }) };
    },
  },
  {
    id: 'nano', name: 'Korg nanoKONTROL2', match: 'nanokontrol2',
    note: '8 knobs with S, 8 M keys, 8 faders with R: 24 executors. Track ◀ ▶ = page.',
    make() {
      const d = draft();
      for (let i = 0; i < 8; i++) {
        d.put('knob', 2 + i, 0, cc(16 + i), undefined, `Knob ${i + 1}`);
        d.put('key', 2 + i, 1, cc(32 + i), undefined, `S ${i + 1}`);
        d.put('key', 2 + i, 2, cc(48 + i), undefined, `M ${i + 1}`);
        d.put('key', 2 + i, 3, cc(64 + i), undefined, `R ${i + 1}`);
        d.put('fader', 2 + i, 4, cc(0 + i), undefined, `Fader ${i + 1}`);
      }
      const tl = d.put('key', 0, 0, cc(58), undefined, 'Track ◀');
      const tr = d.put('key', 1, 0, cc(59), undefined, 'Track ▶');
      const play = d.put('key', 0, 3, cc(41), undefined, 'Play');
      const stop = d.put('key', 1, 3, cc(42), undefined, 'Stop');
      return { ctls: d.ctls, sections: extrasOf([tl, tr, play, stop], { [tl]: 'page_prev', [tr]: 'page_next', [play]: 'key:Go+', [stop]: 'key:Off' }) };
    },
  },
  {
    id: 'apc', name: 'Akai APC mini mk2', match: 'apc mini mk2',
    note: '8 × 8 pads, 8 faders with the track button above: 72 executors. 9th fader = Grand master.',
    make() {
      const d = draft();
      for (let r = 0; r < 8; r++) for (let x = 0; x < 8; x++) d.put('pad', x, r, note((7 - r) * 8 + x));
      for (let i = 0; i < 8; i++) {
        d.put('key', i, 8, note(100 + i), undefined, `Track ${i + 1}`);
        d.put('fader', i, 9, cc(48 + i), undefined, `Fader ${i + 1}`);
      }
      const gm = d.put('fader', 8, 9, cc(56), undefined, 'Master fader');
      return { ctls: d.ctls, sections: extrasOf([gm], { [gm]: 'grand_master' }) };
    },
  },
  {
    id: 'empty', name: 'Empty (draw your own)', match: '',
    note: 'Start with nothing: add rows of knobs, faders and keys, and learn them if it is hardware.',
    make: () => ({ ctls: [], sections: [] }),
  },
];

export function fromTemplate(t: Template, devices: string[], number = 1): Controller {
  const m = t.make();
  const device = t.match ? devices.find((d) => d.toLowerCase().includes(t.match)) ?? '' : '';
  return { id: newId('k'), name: t.name.replace(/ \(.*\)$/, ''), number, device, ...(t.touch ? { touch: true } : {}), ...m };
}
