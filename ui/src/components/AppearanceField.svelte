<script lang="ts">
  // Appearance as a form field: shows the current look; tap opens a dropdown
  // with every appearance as a full tile (AppearancePick), so editors stay short.
  import { engine } from '../lib/engine.svelte';
  import Look from './Look.svelte';
  import AppearancePick from './AppearancePick.svelte';

  let { value, onPick, noneLabel = 'None', title = 'Appearance' }: { value: number | null | undefined; onPick: (id: number | null) => void; noneLabel?: string; title?: string } = $props();
  const cur = $derived(value == null ? undefined : engine.show?.appearances?.find((a) => a.id === value));
  let at = $state<DOMRect | null>(null);
  const W = $derived(at ? Math.max(300, Math.min(440, at.width)) : 300);
  const left = $derived(at ? Math.max(4, Math.min(innerWidth - W - 4, at.left)) : 0);
  const below = $derived(at ? innerHeight - at.bottom > 320 : true);
</script>

<button type="button" class="fld" class:open={!!at} onclick={(e) => (at = at ? null : e.currentTarget.getBoundingClientRect())}>
  <span class="sw">{#if cur}<Look look={cur} />{/if}</span>
  <span class="nm">{#if cur}<span class="n">{cur.id}</span> {cur.name}{:else if value != null}<span class="dim">(differs)</span>{:else}<span class="dim">{noneLabel}</span>{/if}</span>
  <span class="ar">▾</span>
</button>
{#if at}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="veil" onpointerdown={() => (at = null)}></div>
  <div class="cp" role="dialog" aria-label={title} style="left:{left}px;{below ? `top:${at.bottom + 2}px` : `bottom:${innerHeight - at.top + 2}px`};width:{W}px">
    <div class="hd"><b>{title}</b></div>
    <div class="ls"><AppearancePick {value} {noneLabel} onPick={(n) => { onPick(n); at = null; }} /></div>
  </div>
{/if}

<style>
  .fld { display: flex; align-items: center; gap: 8px; width: 100%; height: 40px; padding: 0 8px 0 4px; background: #1b1b1b; border: 1px solid #3a3a3a; color: var(--text); font: inherit; text-align: left; cursor: pointer; }
  .fld.open { border-color: var(--sel-line); }
  .sw { position: relative; flex: none; width: 44px; height: 30px; background: #2a2a2a; overflow: hidden; }
  .nm { flex: 1; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .n { font: 12px var(--mono); color: var(--dim); }
  .ar { color: var(--dim); }
  .veil { position: fixed; inset: 0; z-index: 60; }
  .cp { position: fixed; z-index: 61; background: var(--win); border: 1px solid #4a4a4a; box-shadow: 0 10px 30px #000c; display: flex; flex-direction: column; }
  .hd { padding: 6px 8px; border-bottom: 1px solid var(--line); font-size: 12px; color: var(--bright); }
  .ls { max-height: 320px; overflow-y: auto; padding: 6px; }
</style>
