<script lang="ts">
  // ◂ Page 2 · Band ▸ : the arrows change page, the middle opens the Pages
  // pool as a pop-up (MA3 page selector). Used in the Playbacks title bar,
  // the playback bar and the small Pages window.
  import { engine } from '../lib/engine.svelte';
  import { screens } from '../lib/screen.svelte';
  import { MAX_PAGE, pageName } from '../lib/executors';
  import Icon from './Icon.svelte';

  let { size = 'bar' }: { size?: 'bar' | 'tile' | 'fill' } = $props();
  const page = $derived(engine.snap?.state.page ?? 1);
  const name = $derived(pageName(engine.show, page));
  const go = (p: number) => engine.fire({ cmd: 'page', page: Math.min(MAX_PAGE, Math.max(1, p)) });
  const stop = (e: Event) => e.stopPropagation();
</script>

<div class="ps sz-{size}" onpointerdown={stop} role="group" aria-label="Page selector">
  <button type="button" class="tile c ar" disabled={page <= 1} onclick={() => go(page - 1)} aria-label="Previous page"><Icon n="left" /></button>
  <button type="button" class="tile c sel mid" onclick={() => (screens.popup = { kind: 'pages' })} aria-label="Page {page}{name ? ' ' + name : ''}: open the Pages pool">
    {#if size === 'tile'}<span class="m n">PAGE</span><span class="nm">{page}{name ? ' ' + name : ''}</span>
    {:else}<span><span class="m">{size === 'bar' ? 'Page ' : ''}{page}</span>{#if name}<span class="sep">&nbsp;·&nbsp;</span>{name}{/if}</span>{/if}
  </button>
  <button type="button" class="tile c ar" disabled={page >= MAX_PAGE} onclick={() => go(page + 1)} aria-label="Next page"><Icon n="right" /></button>
</div>

<style>
  .ps { display: flex; gap: 2px; min-width: 0; }
  .ps .tile { padding: 0 6px; }
  .ar:disabled { opacity: .3; }
  .mid { min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; display: block; }
  .sz-bar { height: 20px; }
  .sz-bar .tile { height: 20px; font-size: 11px; }
  .sz-bar .ar { width: 26px; }
  .sz-bar .mid { max-width: 220px; line-height: 18px; }
  .sz-tile { display: grid; grid-template-columns: 1fr 1fr; grid-template-rows: minmax(0, 1fr) clamp(28px, 45%, 56px); height: 100%; }
  .sz-tile .mid { grid-column: 1 / -1; grid-row: 1; display: flex; flex-direction: column; align-items: flex-start; justify-content: space-between; padding: 4px 5px; }
  .sz-tile .ar { grid-row: 2; font-size: 22px; }
  .sz-tile .n { font-size: 9px; color: var(--dim); }
  .sz-tile .nm { font-size: 11px; max-width: 100%; overflow: hidden; text-overflow: ellipsis; }
  .sz-fill { height: 100%; padding: 3px; box-sizing: border-box; }
  .sz-fill .ar { width: 40px; font-size: 16px; }
  .sz-fill .mid { flex: 1; font-size: 14px; display: flex; align-items: center; justify-content: center; }
  .sep { color: var(--dim); }
</style>
