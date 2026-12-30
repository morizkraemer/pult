// Ready-made pick lists for the shared Dropdown (components/PickDropdown):
// speed masters, appearances, exclusive groups. Settings tiles, the Phaser
// editor and Layout fields open these instead of a list under the tile.
import type { PickSpec } from '../components/PickDropdown.svelte';
import type { Show, Snapshot } from './types';
import { SPEED_MASTERS, speedMasterExecs, speedMasterText } from './executors';
import { firstFreeLook } from './appearance';
import { screens } from './screen.svelte';

/** MA3 Select Speed Master: None plus masters 3.1-3.16 with where each sits and its speed. */
export function speedMasterSpec(show: Show | null | undefined, snap: Snapshot | null | undefined, title: string, value: number | null | undefined,
  noneText: string, set: (n: number | null) => void): PickSpec {
  return {
    title, none: true, noneLabel: `None · ${noneText}`, noneOn: !value,
    choices: Array.from({ length: SPEED_MASTERS }, (_, i) => {
      const n = i + 1, at = speedMasterExecs(show, n);
      return { words: String(n), no: `3.${n}`, name: at.length ? `Exec ${at[0].page}.${at[0].slot}` : 'no executor', note: speedMasterText(snap, n), on: value === n };
    }),
    onpick: (w) => set(w == null ? null : Number(w)),
  };
}

/** Appearances with their look; None takes it off; + New opens the editor on the first free number. */
export function appearanceSpec(show: Show | null | undefined, title: string, value: number | null | undefined, noneLabel: string, set: (n: number | null) => void): PickSpec {
  const list = show?.appearances ?? [];
  return {
    title, none: true, noneLabel, noneOn: value == null,
    choices: list.map((a) => ({ words: String(a.id), no: String(a.id), name: a.name || `Appearance ${a.id}`, look: a, on: value === a.id })),
    actions: [{ label: '+ New appearance', run: () => (screens.popup = { kind: 'appearance', id: firstFreeLook(list) }) }],
    onpick: (w) => set(w == null ? null : Number(w)),
  };
}

/** Exclusive groups 1-16 (Pult) with the other sequences in each; 0 = none. */
export function exclusiveSpec(show: Show | null | undefined, seq: { id: number; exclusive_group?: number | null } | null | undefined, set: (n: number) => void): PickSpec {
  return { title: 'Exclusive group', none: true, noneOn: !seq?.exclusive_group,
    choices: Array.from({ length: 16 }, (_, i) => i + 1).map((n) => {
      const m = (show?.sequences ?? []).filter((x) => x.exclusive_group === n && x.id !== seq?.id);
      return { words: String(n), no: String(n), name: m.length ? m.map((x) => x.name || `Seq ${x.id}`).join(', ') : 'empty', on: seq?.exclusive_group === n };
    }),
    onpick: (w) => set(w == null ? 0 : Number(w)) };
}
