<script lang="ts" module>
  import type { Choice } from '../lib/lineCells';
  import { pickTap } from '../lib/pickRule';
  /** One pick list for the shared Dropdown: what a tile or ▾ button offers. */
  export type PickSpec = {
    title: string; /** Help line under the title. */ hint?: string; choices: Choice[]; onpick: (words: string | null) => void;
    none?: boolean; noneLabel?: string; noneOn?: boolean; numbers?: boolean;
    actions?: { label: string; run: () => void }[];
    /** Optional tabs; each choice then needs its tab id in `tabOf`. */
    tabs?: { id: string; label: string }[]; tabOf?: (c: Choice) => string; tab?: string;
    /** Toggles (e.g. Break feature groups): a pick doesn't close the list. */
    multi?: boolean;
    /** Pult's own options, not things from the show: with two of them a tap switches (lib/pickRule). */
    fixed?: boolean;
    /** Always the list, also for one choice (it shows something its tile doesn't). */
    list?: boolean;
    /** Show the choices as tiles instead of rows. */
    tiles?: boolean;
  };
  const tapOf = (s: PickSpec) => pickTap(s.choices.map((c) => !!c.on), { fixed: s.fixed, more: s.list || s.none || s.multi || !!s.actions?.length });
  /** False: its only choice is set, so there is nothing to tap. */
  export const canPick = (s: PickSpec) => tapOf(s).does !== 'nothing';
  /** A tap on what offers this list, by the rule in lib/pickRule: does it at once, or calls `open` for the list. */
  export function tapPick(s: PickSpec, open: () => void) {
    const t = tapOf(s);
    if (t.does === 'list') open();
    else if ('to' in t) s.onpick(s.choices[t.to].words);
  }
</script>

<script lang="ts">
  // Pult's Dropdown for a ready-made list (PickSpec): filters by number or name
  // as you type, closes after a pick. Settings tiles, ▾ buttons and fields use it
  // instead of opening their own list under the tile.
  import { untrack } from 'svelte';
  import Dropdown from './Dropdown.svelte';

  // `make` may read live state: the list (marks, names) follows it while open.
  let { at, spec: make, onclose }: { at: DOMRect; spec: PickSpec | (() => PickSpec); onclose: () => void } = $props();
  const spec = $derived(typeof make === 'function' ? make() : make);
  let filter = $state('');
  // Open on the tab of the current pick, else the first tab with something in it.
  let tab = $state(untrack(() => {
    const cur = spec.choices.find((c) => c.on);
    if (spec.tab) return spec.tab;
    if (spec.tabOf && cur) return spec.tabOf(cur);
    return spec.tabs?.find((t) => spec.choices.some((c) => spec.tabOf?.(c) === t.id))?.id ?? spec.tabs?.[0]?.id ?? '';
  }));
  // Typing searches every tab.
  const shown = $derived.by(() => {
    const f = filter.trim().toLowerCase();
    if (f) return spec.choices.filter((c) => c.no.toLowerCase().startsWith(f) || c.name.toLowerCase().includes(f));
    return spec.tabs?.length && spec.tabOf ? spec.choices.filter((c) => spec.tabOf!(c) === tab) : spec.choices;
  });
  const actions = $derived((spec.actions ?? []).map((a) => ({ label: a.label, run: () => { onclose(); a.run(); } })));
</script>

<Dropdown {at} title={spec.title} hint={spec.hint} bind:filter tabs={spec.tabs ?? []} bind:tab focus={false} choices={shown} numbers={spec.numbers ?? true} tiles={!!spec.tiles}
  none={!!spec.none && !filter.trim()} noneLabel={spec.noneLabel} noneOn={spec.noneOn} {actions}
  onpick={(w) => { const stay = spec.multi; spec.onpick(w); if (!stay) onclose(); }} {onclose} />
