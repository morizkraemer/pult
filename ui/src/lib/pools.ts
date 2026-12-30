/**
 * Every pool in one table (MA3: all pools work alike). The command line
 * reads it for Store, Call, Edit, Copy, Move, Delete and Label, the pool
 * windows for taps, Swipey for its Copy / Move list. A new pool is one more
 * row here plus what it stores.
 *
 * Two homes:
 *  - 'show': the engine's show model (groups, presets, sequences, shapes,
 *    MAtricks, appearances). Copy / Move / Delete / Label are engine edits.
 *  - 'ui': the show's ui map, kept by the screen (views, macros, layouts).
 *    The same verbs run as a PoolAction on the screen.
 */
import type { Show } from './types';
import { presetAddress } from './types';
import { readLayouts, cueRef, type Layout } from './layouts';

export type PoolKind = 'group' | 'preset' | 'sequence' | 'view' | 'macro' | 'shape' | 'layout' | 'matricks' | 'appearance';
export type CopyOption = 'merge' | 'overwrite' | 'swap';

/** Pool objects kept in the ui map, as the screen has them now (names for the Label pop-up). */
export type UiPools = Partial<Record<'view' | 'macro' | 'layout', { id: number; name?: string }[]>>;

export interface PoolDef {
  kind: PoolKind;
  /** Command-line word and display name ("MAtricks 3"). */
  word: string;
  home: 'show' | 'ui';
  /** Store / Call / Edit run on the screen (PoolAction) instead of as engine commands. */
  screen: boolean;
  /** Copy onto a taken slot: what the pop-up offers (Merge only where there is something to merge). */
  copyOver: CopyOption[];
  /** Edit <word> n opens something (an editor, settings, or a window that follows). On an
   * empty slot Edit makes the empty object in every pool, with or without this (MA3). */
  edit?: boolean;
  /** Engine edits that delete these (show pools). */
  remove?: (ids: number[], force: boolean) => Record<string, unknown>[];
}

const del = (kind: string) => (ids: number[], force: boolean) => ids.map((id) => ({ op: `delete_${kind}`, id, ...(force ? { force } : {}) }));

export const POOLS: Record<PoolKind, PoolDef> = {
  group: { kind: 'group', word: 'Group', home: 'show', screen: false, copyOver: ['merge', 'overwrite'], edit: true, remove: del('group') },
  preset: { kind: 'preset', word: 'Preset', home: 'show', screen: false, copyOver: ['merge', 'overwrite'], edit: true },
  sequence: { kind: 'sequence', word: 'Sequence', home: 'show', screen: false, copyOver: ['merge', 'overwrite'], edit: true, remove: del('sequence') },
  shape: { kind: 'shape', word: 'Shape', home: 'show', screen: true, copyOver: ['overwrite'], edit: true, remove: (ids) => ids.map((id) => ({ op: 'delete_shape', id })) },
  matricks: { kind: 'matricks', word: 'MAtricks', home: 'show', screen: true, copyOver: ['overwrite'], edit: true, remove: (ids) => [{ op: 'delete_matricks', ids }] },
  appearance: { kind: 'appearance', word: 'Appearance', home: 'show', screen: true, copyOver: ['overwrite'], edit: true, remove: (ids) => [{ op: 'delete_appearances', ids }] },
  view: { kind: 'view', word: 'View', home: 'ui', screen: true, copyOver: ['overwrite'], edit: true },
  macro: { kind: 'macro', word: 'Macro', home: 'ui', screen: true, copyOver: ['overwrite'], edit: true },
  layout: { kind: 'layout', word: 'Layout', home: 'ui', screen: true, copyOver: ['overwrite'], edit: true },
};

export const POOL_KINDS = Object.keys(POOLS) as PoolKind[];
export const isPool = (k: string): k is PoolKind => k in POOLS;

/** Objects in a pool, with names (presets: id = pool number, all pools together; use presetAddress for them). */
export function poolItems(kind: PoolKind, show: Show, ui?: UiPools): { id: number; name?: string }[] | undefined {
  switch (kind) {
    case 'group': return show.groups;
    case 'sequence': return show.sequences;
    case 'shape': return show.shapes ?? [];
    case 'matricks': return show.matricks ?? [];
    case 'appearance': return show.appearances ?? [];
    case 'preset': return show.presets.map((p) => ({ id: Number(presetAddress(p).split('.')[1]), name: p.name }));
    case 'layout': return ui?.layout ?? readLayouts(show.ui);
    default: return ui?.[kind];
  }
}

/** A screen-side pool command (Store / Call / Edit for screen pools; Copy, Move, Delete, Label for ui-map pools). */
export type PoolAction =
  | { kind: PoolKind; op: 'call' | 'edit'; id: number }
  | { kind: PoolKind; op: 'store'; id?: number; name?: string }
  | { kind: PoolKind; op: 'delete'; ids: number[] }
  | { kind: PoolKind; op: 'label'; id: number; name: string }
  | { kind: PoolKind; op: 'copy' | 'move'; id: number; to: number; overwrite?: boolean; /** several objects (MA3 Thru / +); `id` is the first */ ids?: number[] };

/** A Move renumbered these (ids as words: "3", presets "4.3"): references in the ui map follow. */
export interface Follow { kind: PoolKind; moves: [string, string][] }

/**
 * MA3 Move onto an occupied slot: the object takes the slot and what was
 * there moves one slot on, and so on until an empty slot (the object's own
 * old slot counts as empty). Returns single moves into empty slots, in order;
 * `temp` is a free slot for when the chain runs into the old slot.
 */
export function shiftMoves(used: Iterable<number>, from: number, to: number, temp: number): [number, number][] {
  const taken = new Set(used);
  taken.delete(from);
  const chain: number[] = [];
  let n = to;
  while (taken.has(n)) chain.push(n++);
  const out: [number, number][] = [];
  const ring = chain.length > 0 && n === from;
  if (ring) out.push([from, temp]);
  for (const c of [...chain].reverse()) out.push([c, c + 1]);
  out.push([ring ? temp : from, to]);
  return out;
}

/** MA3 Copy / Move of several objects: they land from `to` on and keep
 * their spacing (Group 1 + 3 At 10 gives 10 and 12). */
export function spacedTargets(srcs: number[], to: number): number[] {
  const lo = Math.min(...srcs);
  return srcs.map((s) => to + s - lo);
}

/**
 * Move several objects at once, the MA3 way: they land spaced from `to`;
 * objects in the way shift on, each to the next slot that is free (the
 * movers' old slots count as free). Returns single moves into empty slots,
 * in order (through a free slot past the end where a chain closes in a ring).
 */
export function multiMoves(used: Iterable<number>, srcs: number[], to: number): [number, number][] {
  const all = [...new Set(used)];
  const S = [...new Set(srcs)].sort((a, b) => a - b);
  const T = spacedTargets(S, to);
  if (T.some((t) => t < 1)) throw new Error('pool slots start at 1');
  if (S.length === 1) return S[0] === to ? [] : shiftMoves(all, S[0], to, Math.max(...all, to) + 1);
  const want = new Map<number, number>(S.map((s, i) => [s, T[i]]));
  const blocked = new Set(T);
  for (const o of all.filter((x) => !want.has(x)).sort((a, b) => a - b)) {
    let n = o;
    while (blocked.has(n)) n++;
    blocked.add(n);
    if (n !== o) want.set(o, n);
  }
  const pending = [...want].filter(([a, b]) => a !== b);
  const occ = new Set(all);
  let temp = Math.max(...all, ...want.values()) + 1;
  const out: [number, number][] = [];
  while (pending.length) {
    const i = pending.findIndex(([, b]) => !occ.has(b));
    const [a, b] = i >= 0 ? pending.splice(i, 1)[0] : pending.shift()!;
    const dest = i >= 0 ? b : temp++;
    out.push([a, dest]);
    occ.delete(a); occ.add(dest);
    if (dest !== b) pending.push([dest, b]);
  }
  return out;
}

/** Copy several objects: [from, to] pairs, spaced from `to`, in an order
 * where no source is overwritten before it is read. */
export function copyPairs(srcs: number[], to: number): [number, number][] {
  const S = [...new Set(srcs)].sort((a, b) => a - b);
  const T = spacedTargets(S, to);
  if (T.some((t) => t < 1)) throw new Error('pool slots start at 1');
  const pairs = S.map((s, i): [number, number] => [s, T[i]]).filter(([a, b]) => a !== b);
  return to > S[0] ? pairs.reverse() : pairs;
}

/** Pool slot numbers an object names: Thru takes the objects in between
 * (open Thru to the end), + adds, - takes out. Only objects that exist. */
export function expandSlots(spans: { from: string; to?: string; sign: 1 | -1 }[], used: number[], word: string, name: (n: number) => string = (n) => `${word} ${n}`): number[] {
  const have = new Set(used);
  const out = new Set<number>();
  for (const s of spans) {
    const a = Number(s.from), b = s.to === undefined ? a : Number(s.to);
    if (!Number.isFinite(a) || Number.isNaN(b)) throw new Error(`${word} numbers, such as ${word} 1 Thru 4`);
    const [lo, hi] = a <= b ? [a, b] : [b, a];
    const hit = s.to === undefined ? (have.has(a) ? [a] : []) : used.filter((x) => x >= lo && x <= hi);
    if (s.to === undefined && !hit.length && s.sign === 1) throw new Error(`no ${name(a)}`);
    for (const x of hit) (s.sign === 1 ? out.add(x) : out.delete(x));
  }
  if (!out.size) throw new Error(`no ${word} there`);
  return [...out].sort((a, b) => a - b);
}

/** The whole Move as old -> new numbers (a chain through `temp` collapses). */
export function netMoves(moves: [number, number][]): [number, number][] {
  const at = new Map<number, number>(); // where each original now sits
  const orig = new Map<number, number>(); // slot -> original
  for (const [a, b] of moves) { const o = orig.get(a) ?? a; orig.delete(a); orig.set(b, o); at.set(o, b); }
  return [...at].filter(([o, n]) => o !== n);
}

type Item = { id: number; name?: string };

/**
 * Copy / Move inside a ui-map list, the MA3 way: a Move onto a taken slot
 * shifts the objects there on; a Copy onto one needs Overwrite. `fresh`
 * makes the copy (a copied view starts unlocked). Returns the new list and
 * the renumbering.
 */
export function copyInList<T extends Item>(list: T[], word: string, id: number, to: number, moving: boolean, overwrite = false, fresh: (x: T) => T = (x) => x): { list: T[]; moves: [number, number][] } {
  const src = list.find((x) => x.id === id);
  if (!src) throw new Error(`no ${word} ${id}`);
  if (id === to) return { list, moves: [] };
  const put = (l: T[], x: T) => [...l.filter((y) => y.id !== x.id), x].sort((a, b) => a.id - b.id);
  if (list.some((x) => x.id === to)) {
    if (!moving) {
      if (!overwrite) throw new Error(`${word} ${to} is not empty: Copy ${word} ${id} At ${to} /Overwrite`);
      return { list: put(list, { ...fresh(src), id: to }), moves: [] };
    }
    const ids = list.map((x) => x.id);
    const moves = shiftMoves(ids, id, to, Math.max(...ids) + 1);
    let l = list;
    for (const [f, t] of moves) { const x = l.find((y) => y.id === f)!; l = put(l.filter((y) => y.id !== f), { ...x, id: t }); }
    return { list: l, moves: netMoves(moves) };
  }
  if (!moving) return { list: put(list, { ...fresh(src), id: to }), moves: [] };
  return { list: put(list.filter((x) => x.id !== id), { ...src, id: to }), moves: [[id, to]] };
}

/** Copy / Move several objects inside a ui-map list (MA3 spacing and shifting, see multiMoves). */
export function copyManyInList<T extends Item>(list: T[], word: string, ids: number[], to: number, moving: boolean, overwrite = false, fresh: (x: T) => T = (x) => x): { list: T[]; moves: [number, number][] } {
  for (const id of ids) if (!list.some((x) => x.id === id)) throw new Error(`no ${word} ${id}`);
  const put = (l: T[], x: T) => [...l.filter((y) => y.id !== x.id), x].sort((a, b) => a.id - b.id);
  if (moving) {
    const moves = multiMoves(list.map((x) => x.id), ids, to);
    let l = list;
    for (const [f, t] of moves) { const x = l.find((y) => y.id === f)!; l = put(l.filter((y) => y.id !== f), { ...x, id: t }); }
    return { list: l, moves: netMoves(moves) };
  }
  const pairs = copyPairs(ids, to);
  const taken = pairs.filter(([, b]) => list.some((x) => x.id === b));
  if (taken.length && !overwrite) throw new Error(`${word} ${taken.map(([, b]) => b).join(', ')} not empty: add /Overwrite`);
  let l = list;
  for (const [f, t] of pairs) l = put(l, { ...fresh(l.find((y) => y.id === f)!), id: t });
  return { list: l, moves: [] };
}

export function deleteInList<T extends Item>(list: T[], word: string, ids: number[]): T[] {
  const left = list.filter((x) => !ids.includes(x.id));
  if (left.length === list.length) throw new Error(`no ${word} ${ids.join(', ')}`);
  return left;
}

export function labelInList<T extends Item>(list: T[], word: string, id: number, name: string): T[] {
  if (!list.some((x) => x.id === id)) throw new Error(`no ${word} ${id}`);
  return list.map((x) => (x.id === id ? { ...x, name } : x));
}

// --------------------------------------------------- references follow ----


/** A Move renumbered pool objects: layout elements that show them (and
 * their Copy-into targets, busking groups, cue elements of a moved
 * sequence) follow; for appearances, the looks of layouts and elements. */
export function followInLayouts(ls: Layout[], f: Follow): Layout[] {
  const m = new Map(f.moves);
  const to = (id: number | string | undefined) => (id === undefined ? undefined : m.get(String(id)));
  return ls.map((l) => {
    let changed = false;
    const items = l.items.map((it) => {
      let n = it;
      if (f.kind === 'appearance') {
        const a = to(it.appearance), b = to(it.litAppearance);
        if (a) n = { ...n, appearance: Number(a) };
        if (b) n = { ...n, litAppearance: Number(b) };
      } else if (it.obj) {
        const o = it.obj;
        let obj = o;
        const t = o.kind === f.kind ? to(o.id) : undefined;
        if (t) obj = { ...obj, id: typeof o.id === 'number' ? Number(t) : t };
        if (f.kind === 'sequence' && o.kind === 'cue') { const r = cueRef(o.id), s = to(r.seq); if (s) obj = { ...obj, id: `${s}.${r.cue}` }; }
        if (f.kind === 'group' && o.group !== undefined) { const g = to(o.group); if (g) obj = { ...obj, group: Number(g) }; }
        if (obj !== o) n = { ...n, obj };
        const into = it.action === 'into' && o.kind === f.kind ? to(it.into) : undefined;
        if (into) n = { ...n, into };
      }
      if (n !== it) changed = true;
      return n;
    });
    let out = changed ? { ...l, items } : l;
    const look = f.kind === 'appearance' ? to(l.appearance) : undefined;
    if (look) out = { ...out, appearance: Number(look) };
    return out;
  });
}

/** Objects wearing a moved appearance keep wearing it. */
export function followLooks<T extends { appearance?: number | null }>(list: T[], f: Follow): T[] {
  if (f.kind !== 'appearance') return list;
  const m = new Map(f.moves);
  return list.map((x) => { const t = x.appearance != null ? m.get(String(x.appearance)) : undefined; return t ? { ...x, appearance: Number(t) } : x; });
}
