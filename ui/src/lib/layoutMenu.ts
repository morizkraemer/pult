// Layout menu elements: does a pick close the list? Only when the entries
// replace each other (one at a time). When any two of them can be on
// together, the list stays open until a tap outside. Pure functions, tested.

import { groupOf } from './attributes';
import { cueRef, type LayoutItem } from './layouts';
import type { StoredMatricks } from './matricksState.svelte';
import { presetPhaser } from './phaser';
import { presetAttributes } from './presetSteps';
import { NO_AXIS, NO_MATRICKS, presetAddress, type Show } from './types';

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
/** Headings for a menu that stays open: entries under one heading replace each other
 * ("Color"); one that takes more says so ("Dimmer + Color"). Null: nothing to tell
 * apart (every entry stands alone, or the menu is exclusive anyway). */
export function menuSections(it: LayoutItem, show: Show, pool: StoredMatricks[]): Map<number | string, string> | null {
  if (!menuStays(it, show, pool)) return null;
  const by = new Map<number | string, string>();
  for (const id of it.menu ?? []) {
    const s = slots(it, id, show, pool);
    const free = it.obj!.kind === 'sequence' && !!s?.has(`sequence ${id}`);
    by.set(id, !s ? 'Empty' : free ? 'Not exclusive' : [...s].sort().map(title).join(' + '));
  }
  const names = [...by.values()].filter((n) => n !== 'Empty' && n !== 'Not exclusive');
  return new Set(names).size < names.length ? by : null;
}

/** True: two entries of this menu can be on together, so a pick leaves the list open. */
export function menuStays(it: LayoutItem, show: Show, pool: StoredMatricks[]): boolean {
  const all = (it.menu ?? []).map((id) => slots(it, id, show, pool)).filter((s) => s !== null);
  return all.some((a, i) => all.slice(i + 1).some((b) => ![...a].some((x) => b.has(x))));
}
