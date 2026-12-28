<script lang="ts">
  // Pages pool (board 13 / 13B): one tile per page. A tap goes to the page,
  // or completes the command line (Label / Delete / Copy … Page n), as on
  // MA3. Large: name, executor count and running sequences. Medium: name and
  // a green dot. Small (3 × 1): just the page selector.
  import { findLook } from '../lib/appearance';
  import { cellsContext, layoutPx } from '../lib/winSize';
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import type { SwipeTarget } from '../lib/swipey.svelte';
  import { pageList } from '../lib/executors';
  import PageSelector from '../components/PageSelector.svelte';
  import Pool from '../components/Pool.svelte';
  import type { PoolHead } from '../lib/layout';
  import type { Tile } from '../lib/types';

  // head: placed as a window, it is a pool like the others (one page per grid cell, title block).
  // Without it (the Pages pop-up) it keeps its own large / medium / small layouts.
  let { onPicked, head }: { onPicked?: () => void; head?: PoolHead } = $props();

  let rawW = $state(0);
  let rawH = $state(0);
  // Layout choices follow grid cells, so they match on every screen (lib/winSize layoutPx).
  const winCells = cellsContext();
  const W = $derived(layoutPx(winCells, rawW, 0).w);
  const H = $derived(layoutPx(winCells, 0, rawH).h);
  const size = $derived(W === 0 ? 'l' : H < 90 || W < 150 ? 's' : W < 380 || H < 200 ? 'm' : 'l');
  const tileW = $derived(size === 'l' ? 120 : 76);
  const tileH = $derived(size === 'l' ? 76 : 40);
  const fit = $derived(Math.max(1, Math.floor((W + 3) / (tileW + 3))) * Math.max(1, Math.floor((H + 3) / (tileH + 3))));
  const pages = $derived(pageList(engine.show, engine.snap, fit));
  const current = $derived(engine.snap?.state.page ?? 1);

  const tiles = $derived<Tile[]>(pages.filter((p) => p.executors || p.name || p.number === current)
    .map((p) => ({ id: p.number, label: p.name || `Page ${p.number}`, look: findLook(engine.show, engine.show?.pages?.find((x) => x.number === p.number)?.appearance), state: p.number === current ? 'sel' : '', cls: p.running ? 'running' : '' })));

  const swipe = (t: Tile, empty: boolean): SwipeTarget => ({ words: `Page ${t.id}`, name: t.label, empty });

  function tap(n: number) {
    ui.object(`Page ${n}`, () => engine.fire({ cmd: 'page', page: n }));
    onPicked?.();
  }
</script>

{#snippet dot(t: Tile)}{#if t.cls === 'running'}<span class="dot" title="Sequences running on this page"></span>{/if}{/snippet}

{#if head}
  <Pool title="Pages" bare {head} {tiles} columns={0} onTap={(n) => tap(n)} {swipe} extra={dot} />
{:else}
<div class="pp sz-{size}" bind:clientWidth={rawW} bind:clientHeight={rawH}>
  {#if size === 's'}
    <PageSelector size="fill" />
  {:else}
    <div class="grid" style="grid-template-columns:repeat(auto-fill,minmax({tileW}px,1fr));grid-auto-rows:{tileH}px">
      {#each pages as p (p.number)}
        <button type="button" class="tile pg" class:cur={p.number === current} class:empty={!p.executors && !p.name}
          onclick={() => tap(p.number)} aria-label="Page {p.number}{p.name ? ' ' + p.name : ''}">
          <span class="top"><span class="m n">{p.number}</span>
            {#if p.running}<span class="dot" title="{p.running} running"></span>{#if size === 'l'}<span class="m rc">{p.running}</span>{/if}{/if}</span>
          <span class="nm">{p.name || (p.executors ? `Page ${p.number}` : '')}</span>
          {#if size === 'l'}
            {#if p.runningNames.length}<span class="run">{p.runningNames.join(' · ')}</span>
            {:else if p.executors}<span class="dim ex">{p.executors} executor{p.executors === 1 ? '' : 's'}</span>{/if}
          {/if}
        </button>
      {/each}
    </div>
  {/if}
</div>
{/if}

<style>
  .pp { height: 100%; overflow: auto; }
  .grid { display: grid; gap: 3px; padding: 3px; }
  .pg { display: flex; flex-direction: column; align-items: flex-start; gap: 1px; padding: 4px 6px; min-width: 0; text-align: left; overflow: hidden; }
  .pg.cur { border-color: var(--sel-line); background: var(--sel-bg); }
  .pg.cur .nm { color: var(--sel); }
  .pg.empty .nm { color: var(--dim); }
  .top { display: flex; align-items: center; gap: 4px; width: 100%; }
  .n { font-size: 9px; color: var(--dim); }
  .dot { display: block; width: 7px; height: 7px; border-radius: 50%; background: var(--run); margin-left: auto; }
  .rc { font-size: 9px; color: var(--run); }
  .nm { font-size: 12px; max-width: 100%; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .sz-m .nm { font-size: 11px; }
  .run, .ex { font-size: 10px; max-width: 100%; overflow: hidden; text-overflow: ellipsis; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; }
  .run { color: var(--run); }
</style>
