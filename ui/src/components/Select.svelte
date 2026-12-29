<script lang="ts" generics="V extends string | number">
  // Pult's one dropdown as a form field (replaces the browser's <select>, which looks and
  // behaves differently on every device): shows the chosen option, a tap opens the
  // Dropdown list (typing filters, wheel / encoder move the list cursor).
  import { untrack } from 'svelte';
  import Dropdown from './Dropdown.svelte';
  import Icon from './Icon.svelte';

  let { value = $bindable(), options, onchange, placeholder = 'Choose…', title = '', label = '', autoOpen = false, onclose, class: cls = '' }: {
    value: V | undefined; options: { value: V; label: string; disabled?: boolean }[]; onchange?: (v: V) => void;
    placeholder?: string; title?: string; label?: string; autoOpen?: boolean; onclose?: () => void; class?: string;
  } = $props();

  let btn: HTMLButtonElement | undefined = $state();
  let at = $state<DOMRect | null>(null);
  let filter = $state('');
  const cur = $derived(options.find((o) => o.value === value));
  const open = () => { filter = ''; at = btn?.getBoundingClientRect() ?? null; };
  const close = () => { at = null; onclose?.(); };
  $effect(() => { if (untrack(() => autoOpen) && btn) open(); });
  const choices = $derived(options.filter((o) => !o.disabled && (!filter.trim() || o.label.toLowerCase().includes(filter.trim().toLowerCase())))
    .map((o) => ({ words: String(o.value), no: '', name: o.label, on: o.value === value })));
</script>

<button type="button" class="sdd {cls}" bind:this={btn} {title} aria-label={label || undefined} aria-haspopup="listbox" onclick={open}>
  <span class="v">{#if cur}{cur.label}{:else}<span class="dim">{placeholder}</span>{/if}</span><span class="car"><Icon n="down" /></span>
</button>
{#if at}
  <Dropdown {at} title={label || title || 'Choose'} bind:filter {choices} numbers={false}
    onpick={(w) => { const o = options.find((x) => String(x.value) === w); if (o) { value = o.value; onchange?.(o.value); } close(); }}
    onclose={close} />
{/if}

<style>
  .sdd { display: inline-flex; align-items: center; gap: 6px; min-width: 0; max-width: 100%; height: 30px; padding: 0 8px; text-align: left;
    background: #0f0f0f; border: 1px solid #444; border-radius: 2px; color: var(--bright); font: inherit; cursor: pointer; }
  .sdd:hover { border-color: #666; }
  .sdd .v { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sdd .car { color: var(--dim); }
</style>
