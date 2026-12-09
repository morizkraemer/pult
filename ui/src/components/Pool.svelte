<script lang="ts">
  import { scrollbar } from '../lib/scrollbar';
  // A pool window: numbered tiles, empty slots up to the next full row.
  import type { Tile } from '../lib/types';
  import { swipeTile, type SwipeTarget } from '../lib/swipey.svelte';
  import type { PoolHead } from '../lib/layout';
  import type { Snippet } from 'svelte';
  // columns 0 = as many as fit; showEmpty false = only stored objects.
  // swipe: the tile's object for Swipey commands (hold or drag out); none = no Swipey.
  let { title, info = '', tiles, columns = 5, minSlots = 10, onTap, swipe, style = '', bare = false, showEmpty = true, head, extra }:
    { title: string; info?: string; tiles: Tile[]; columns?: number; minSlots?: number; onTap: (id: number, empty: boolean) => void;
      swipe?: (t: Tile, empty: boolean) => SwipeTarget | null; style?: string; bare?: boolean; showEmpty?: boolean;
      /** Title tile in the first cell (MA3 pool title field): the window has no title bar and its objects are one screen grid cell each. */
      head?: PoolHead;
      /** Drawn in a stored tile's top right corner (a shape's curve, a page's running dot). */
      extra?: Snippet<[Tile]> } = $props();

  // With a title tile the pool follows the screen grid: as many columns as the window has cells.
  const cols = $derived(head ? (columns > 0 ? columns : head.w) : columns);
  const oneRow = $derived(!!head && head.h === 1 && cols > 1);
  const slots = $derived.by(() => {
    if (!showEmpty) return [...tiles].sort((a, b) => a.id - b.id);
    if (head) {
      // One row high: the pinned title would hide the first slot of every later row, so each row keeps that cell free.
      const per = oneRow ? cols - 1 : cols;
      const max = Math.max(cols * head.h - 1, ...tiles.map((t) => t.id));
      const count = oneRow ? Math.ceil(max / per) * per : Math.ceil((max + 1) / cols) * cols - 1;
      const byId = new Map(tiles.map((t) => [t.id, t]));
      return Array.from({ length: count }, (_, i) => byId.get(i + 1) ?? { id: i + 1, label: '' });
    }
    const max = Math.max(minSlots, ...tiles.map((t) => t.id));
    const count = columns > 0 ? Math.ceil(max / columns) * columns : max;
    const byId = new Map(tiles.map((t) => [t.id, t]));
    return Array.from({ length: count }, (_, i) => byId.get(i + 1) ?? { id: i + 1, label: '' });
  });
</script>

{#snippet grid()}
  <div class="grid" class:cells={!!head} style="grid-template-columns:{cols > 0 ? `repeat(${cols},minmax(0,1fr))` : 'repeat(auto-fill,minmax(78px,1fr))'};--rows:{head?.h ?? 1};--cols:{cols || 1}">
    {#if head}
      <button type="button" class="tile title" aria-label="{head.title}: tap for settings, drag to move" onpointerdown={head.move}>
        <span class="n">≡{#if head.mark}<i>{head.mark}</i>{/if}</span><span class="l" style="--ch:{Math.max(4, head.title.length)}">{head.title}</span>
      </button>
    {/if}
    {#each slots as t, i (t.id)}
      {#if oneRow && i > 0 && i % (cols - 1) === 0}<span aria-hidden="true"></span>{/if}
      <button type="button" class="tile {t.state ?? ''} {t.cls ?? ''} {t.label ? '' : 'emp'}" style={t.swatch ? `border-top:4px solid ${t.swatch}` : ''}
        onclick={() => onTap(t.id, !t.label)} use:swipeTile={() => swipe?.(t, !t.label) ?? null}>
        <span class="n">{t.id}</span>{#if t.phaser}<span class="ph" title="Holds a phaser">∿</span>{/if}{#if extra && t.label}<span class="ex">{@render extra(t)}</span>{/if}<span class="l">{t.label}</span>
      </button>
    {/each}
  </div>
{/snippet}

{#if bare}
  {@render grid()}
{:else}
<section class="win" {style} aria-label={title}>
  <div class="wt"><b>{title}</b><span>{info}</span></div>
  <div class="wb" use:scrollbar>{@render grid()}</div>
</section>
{/if}

<style>
  .grid { display: grid; gap: 2px; padding: 3px; }
  .grid .tile { height: 54px; position: relative; }
  /* One object per screen grid cell: rows divide the window height exactly. */
  /* Small pools give up padding, not tile height: 0 at one row, 1.5 px at two, 3 px from three rows on,
     so a tile is one screen cell minus 6 px in every pool up to three rows. */
  .grid.cells { gap: 3px; --pv: min(3px, calc((var(--rows) - 1) * 1.5px)); padding: var(--pv) 3px;
    --rh: calc((100cqh - 2 * var(--pv) - (var(--rows) - 1) * 3px) / var(--rows)); grid-auto-rows: var(--rh);
    /* One small dot where four slots meet, in the gap between them. */
    --px: calc((100cqw - 3px) / var(--cols)); --py: calc(var(--rh) + 3px);
    background-image: radial-gradient(circle, #3a3a3a 1px, transparent 1.4px); background-size: var(--px) var(--py);
    background-position: calc(1.5px - var(--px) / 2) calc(var(--pv) - 1.5px - var(--py) / 2); }
  .grid.cells .tile { height: auto; scroll-snap-align: start; scroll-margin-top: var(--pv); }
  /* Stored objects stand out from the slab: lighter fill, brighter label. */
  .grid.cells .tile:not(.emp):not(.sel):not(.run):not(.title) { background: #262626; border-color: #404040; color: var(--bright); }
  .grid.cells .tile.run { background: #1b261d; }
  /* Empty slots: a faint outline and number, clearly behind the stored objects. */
  .grid.cells .tile.emp { background: none; border-color: transparent; opacity: 1; }
  .grid.cells .tile.emp .n { color: #4d4d4d; }
  /* The title is not a tile: a colour block with square edges, flush with the window's top left
     corner and joined to the colour line along the window's top (ScreenGrid .poolwin). */
  .grid .tile.title { position: sticky; top: 0; z-index: 1; margin: calc(-1 * var(--pv, 3px)) -1.5px calc(-1 * min(1.5px, var(--pv, 3px))) -3px; border: 0; border-radius: 0;
    background: var(--pool-c, #2b5278); padding: 6px 6px 5px 8px; cursor: grab; touch-action: none; }
  .title .n { font-family: inherit; font-size: 12px; line-height: 1; color: rgba(255, 255, 255, .7); display: flex; justify-content: space-between; }
  .title .n i { font: 9px var(--mono); font-style: normal; color: rgba(255, 255, 255, .7); }
  /* The name is as large as its cell allows (13 px at most), so long names shrink instead of being cut. */
  .title .l { color: #fff; font-weight: 700; letter-spacing: -.2px; text-overflow: clip;
    font-size: clamp(7px, calc((100cqw / var(--cols) - 17px) / (var(--ch) * .57)), 13px); }
  .ex { position: absolute; top: 3px; right: 4px; line-height: 0; }
  .ph { position: absolute; top: 2px; right: 4px; color: var(--phaser); font-size: 12px; line-height: 1; }
</style>
