// Layout menu elements: does a pick close the list? Only when the entries
// replace each other (one at a time). When any two of them can be on
// together, the list stays open until a tap outside. Pure functions, tested.

import { groupOf } from './attributes';
import { cueRef, type LayoutItem } from './layouts';
import { ROW_COLOURS } from './matricks';
import type { StoredMatricks } from './matricksState.svelte';
import { presetPhaser } from './phaser';
import { presetAttributes } from './presetSteps';
import { NO_AXIS, NO_MATRICKS, PRESET_POOLS, presetAddress, type Show } from './types';

type Mx = StoredMatricks['matricks'];
/** MAtricks features (into.rs family()): every setting is its own, on any axis; a mode goes with its setting. */
export const MX_LAYERS = ['fade', 'delay', 'speed', 'phase'];
export const MX_TOP = ['shuffle_mode', 'invert_style', 'transform', 'align', 'align_transition'] as const;
export const mxFam = (k: string) => (k === 'shuffle_mode' ? 'shuffle' : k === 'invert_style' ? 'invert' : k === 'align_transition' ? 'align' : k);
export const mxPlain = (k: string) => (MX_LAYERS.includes(k) || k === 'step' ? null : (NO_AXIS as unknown as Record<string, unknown>)[k] ?? null);
export const mxTop = (m: Mx, k: string) => JSON.stringify((m as unknown as Record<string, unknown>)[k] ?? (NO_MATRICKS as unknown as Record<string, unknown>)[k]);
/** The features a MAtricks object sets (what differs from plain). */
export const mxFams = (m: Mx): Set<string> => new Set([
  ...(['x', 'y', 'z'] as const).flatMap((ax) => Object.entries(m[ax]).filter(([k, v]) => v !== null && v !== undefined && JSON.stringify(v) !== JSON.stringify(mxPlain(k))).map(([k]) => mxFam(k))),
  ...MX_TOP.filter((k) => mxTop(m, k) !== mxTop(NO_MATRICKS, k)).map(mxFam)]);

/** What an entry takes for itself: two entries with a slot in common replace each other. Null: it sets nothing. */
function slots(it: LayoutItem, id: number | string, show: Show, pool: StoredMatricks[]): Set<string> | null {
  const kind = it.obj!.kind, a = it.action ?? 'default';
  if (a === 'into' && it.intoMode === 'overwrite') return new Set(['all']);
  switch (kind) {
    case 'group': return new Set([`group ${id}`]); // selections and targets add up
    case 'preset': { // Blue replaces Red, but a dimmer sits beside them
      const p = show.presets.find((x) => presetAddress(x) === String(id));
      const out = new Set<string>(p ? presetAttributes(p).map((x) => groupOf(x).kind) : []);
      if (p && a === 'into' && presetPhaser(p)) out.add('moving'); // the target holds one phaser
      return out.size ? out : null;
    }
    case 'matricks': { // Copy into merges by setting (fades replace each other, Wings and Block combine); a call replaces all
      if (a !== 'into') return new Set(['all']);
      const m = pool.find((x) => x.id === Number(id));
      const f = m ? mxFams(m.matricks) : null;
      return f?.size ? f : null;
    }
    case 'cue': return new Set([`sequence ${cueRef(id).seq}`]); // one cue per sequence
    case 'sequence': { // sequences run side by side, unless they share an exclusive group; one is selected
      if (a === 'default' || a === 'goto') return new Set(['all']);
      const x = show.sequences.find((q) => q.id === Number(id))?.exclusive_group;
      return new Set([x ? `exclusive group ${x}` : `sequence ${id}`]);
    }
    default: return new Set(['all']); // views, macros
  }
}

const NAMES: Record<string, string> = { moving: 'Phaser' };
const title = (slot: string) => NAMES[slot] ?? slot[0].toUpperCase() + slot.slice(1);
/** Marks for a menu that stays open: entries that share a mark replace each other
 * ("Color"); one that takes more has several. No mark: goes together with everything. */
export function menuMarks(it: LayoutItem, show: Show, pool: StoredMatricks[]): Map<number | string, { names: string[]; colors: string[] }> {
  if (!menuStays(it, show, pool)) return new Map();
  const all = (it.menu ?? []).map((id) => ({ id, s: [...(slots(it, id, show, pool) ?? [])] }));
  const shared = [...new Set(all.flatMap((x) => x.s))].filter((k) => all.filter((x) => x.s.includes(k)).length > 1);
  return new Map(all.map(({ id, s }) => {
    const mine = shared.filter((k) => s.includes(k));
    return [id, { names: mine.map(title), colors: mine.map((k) => ROW_COLOURS[shared.indexOf(k) % ROW_COLOURS.length]) }];
  }));
}

/** An entry's categories, without what is only its own (a group, a free sequence, "replaces everything"). */
const cats = (it: LayoutItem, id: number | string, show: Show, pool: StoredMatricks[]) =>
  [...(slots(it, id, show, pool) ?? [])].filter((k) => k !== 'all' && k !== 'moving' && k !== `group ${id}` && k !== `sequence ${id}`);

/** The menu has more than one category, so sorting by it means something. */
export const menuSortable = (it: LayoutItem, show: Show, pool: StoredMatricks[]) =>
  new Set((it.menu ?? []).map((id) => cats(it, id, show, pool).sort().join('+'))).size > 1;

/** The menu's objects in the order the list shows them. By category: presets in pool order
 * (Dimmer, Position ...), the rest as they first come up; entries with several categories
 * after those with one, entries with none last. Inside a category the own order stays. */
export function menuOrder(it: LayoutItem, show: Show, pool: StoredMatricks[]): (number | string)[] {
  const ids = it.menu ?? [];
  if (it.menuSort !== 'category') return ids;
  const all = ids.map((id) => ({ id, c: cats(it, id, show, pool) }));
  const order: string[] = it.obj!.kind === 'preset' ? PRESET_POOLS.map((p) => p.kind) : [...new Set(all.flatMap((x) => x.c))];
  const key = (c: string[]) => [c.length || Infinity, ...c.map((k) => order.indexOf(k)).sort((a, b) => a - b)];
  const cmp = (a: number[], b: number[]) => { for (let i = 0; i < Math.min(a.length, b.length); i++) if (a[i] !== b[i]) return a[i] < b[i] ? -1 : 1; return 0; };
  return all.map((x) => ({ id: x.id, k: key(x.c) })).sort((a, b) => cmp(a.k, b.k)).map((x) => x.id);
}

/** True: two entries of this menu can be on together, so a pick leaves the list open. */
export function menuStays(it: LayoutItem, show: Show, pool: StoredMatricks[]): boolean {
  const all = (it.menu ?? []).map((id) => slots(it, id, show, pool)).filter((s) => s !== null);
  return all.some((a, i) => all.slice(i + 1).some((b) => ![...a].some((x) => b.has(x))));
}

/** Touch = Next entry fits this menu: one entry at a time, and Pult can tell which one is on.
 * Calls (a view, macro, preset, MAtricks) leave nothing lit to count on from; Load and Off don't light their entry. */
export function menuSteps(it: LayoutItem, show: Show, pool: StoredMatricks[]): boolean {
  const kind = it.obj?.kind, a = it.action ?? 'default';
  if (kind === 'sequence' && a === 'goto') return true;
  if ((it.menu?.length ?? 0) < 2 || menuStays(it, show, pool)) return false;
  return a === 'into' || (kind === 'cue' && (a === 'default' || a === 'toggle')) || (kind === 'sequence' && (a === 'go' || a === 'toggle'));
}

/** Entries that can't light up (an empty preset, plain MAtricks) are passed over, or stepping would stick there. */
export const canLight = (it: LayoutItem, id: number | string, show: Show, pool: StoredMatricks[]) => slots(it, id, show, pool) !== null;

/** The entry a touch runs: the one after the lit one, around to the first; none lit: the first.
 * `sent` = the last step while its echo is still on the way (quick touches). Lit entries are
 * passed over: Copy into would take them out again. */
export function nextEntry(list: { words: string; on: boolean }[], sent?: string): string | undefined {
  const at = list.findIndex((c) => c.words === sent);
  if (at >= 0) return list[(at + 1) % list.length].words;
  const lit = list.findIndex((c) => c.on);
  return [...list.slice(lit + 1), ...list.slice(0, lit + 1)].find((c) => !c.on)?.words;
}
