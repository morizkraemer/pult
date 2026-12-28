<script lang="ts">
  // Appearance as a form field: shows the current look; tap (or hold /
  // right-click) opens Pult's Dropdown with every appearance and its look.
  import { engine } from '../lib/engine.svelte';
  import Look from './Look.svelte';
  import PickDropdown from './PickDropdown.svelte';
  import { appearanceSpec } from '../lib/pickSpecs';
  import Icon from './Icon.svelte';

  let { value, onPick, noneLabel = 'None', title = 'Appearance' }: { value: number | null | undefined; onPick: (id: number | null) => void; noneLabel?: string; title?: string } = $props();
  const cur = $derived(value == null ? undefined : engine.show?.appearances?.find((a) => a.id === value));
  let at = $state<DOMRect | null>(null);
</script>

<button type="button" class="fld" class:open={!!at} aria-haspopup="listbox" onclick={(e) => (at = at ? null : e.currentTarget.getBoundingClientRect())}
  oncontextmenu={(e) => { e.preventDefault(); at = e.currentTarget.getBoundingClientRect(); }}>
  <span class="sw">{#if cur}<Look look={cur} />{/if}</span>
  <span class="nm">{#if cur}<span class="n">{cur.id}</span> {cur.name}{:else if value != null}<span class="dim">(differs)</span>{:else}<span class="dim">{noneLabel}</span>{/if}</span>
  <span class="ar"><Icon n="down" /></span>
</button>
{#if at}
  <PickDropdown {at} spec={() => appearanceSpec(engine.show, title, value, noneLabel, onPick)} onclose={() => (at = null)} />
{/if}

<style>
  .fld { display: flex; align-items: center; gap: 8px; width: 100%; height: 40px; padding: 0 8px 0 4px; background: #1b1b1b; border: 1px solid #3a3a3a; color: var(--text); font: inherit; text-align: left; cursor: pointer; }
  .fld.open { border-color: var(--sel-line); }
  .sw { position: relative; flex: none; width: 44px; height: 30px; background: #2a2a2a; overflow: hidden; }
  .nm { flex: 1; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .n { font: 12px var(--mono); color: var(--dim); }
  .ar { color: var(--dim); }
</style>
