<script lang="ts">
  // The Dropdown of one recipe line cell (Selection, Values, MAtricks), with a
  // tab per pool where the cell spans several (Values: the preset pools, like
  // the Layout editor's Object list). Typing searches every tab. Used by the
  // Sequence sheet's line cells and the line editor pop-up.
  import { untrack } from 'svelte';
  import { cellChoices, cellStartTab, cellTabOf, cellTabs, type LineCell } from '../lib/lineCells';
  import type { CueLine, Show } from '../lib/types';
  import Dropdown from './Dropdown.svelte';

  let { at, title, show, line, cell, none = false, actions = [], ontype, onpick, onclose }: {
    at: DOMRect; title: string; show: Show; line: CueLine; cell: LineCell; none?: boolean;
    actions?: { label: string; run: () => void }[];
    ontype?: (text: string) => void; onpick: (words: string | null) => void; onclose: () => void;
  } = $props();

  let filter = $state('');
  const all = $derived(cellChoices(show, line, cell));
  const tabs = $derived(cellTabs(cell));
  let tab = $state(untrack(() => cellStartTab(cell, all)));
  const shown = $derived(filter.trim() ? cellChoices(show, line, cell, filter) : tabs.length ? all.filter((c) => cellTabOf(cell, c) === tab) : all);
</script>

<Dropdown {at} {title} bind:filter {tabs} bind:tab choices={shown} none={none && !filter.trim()} {actions} {ontype} {onpick} {onclose} />
