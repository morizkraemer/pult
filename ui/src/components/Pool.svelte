<script lang="ts">
  import { scrollbar } from '../lib/scrollbar';
  // A pool window: numbered tiles, empty slots up to the next full row.
  import type { Tile } from '../lib/types';
  import { swipeTile, type SwipeTarget } from '../lib/swipey.svelte';
  import type { PoolHead } from '../lib/layout';
  // columns 0 = as many as fit; showEmpty false = only stored objects.
  // swipe: the tile's object for Swipey commands (hold or drag out); none = no Swipey.
  let { title, info = '', tiles, columns = 5, minSlots = 10, onTap, swipe, style = '', bare = false, showEmpty = true, head }:
    { title: string; info?: string; tiles: Tile[]; columns?: number; minSlots?: number; onTap: (id: number, empty: boolean) => void;
      swipe?: (t: Tile, empty: boolean) => SwipeTarget | null; style?: string; bare?: boolean; showEmpty?: boolean;
      /** Title tile in the first cell (MA3 pool title field): the window has no title bar and its objects are one screen grid cell each. */
      head?: PoolHead } = $props();

  // With a title tile the pool follows the screen grid: as many columns as the window has cells.
  const cols = $derived(head ? (columns > 0 ? columns : head.w) : columns);
  const slots = $derived.by(() => {
    if (!showEmpty) return [...tiles].sort((a, b) => a.id - b.id);
    if (head) {
      const max = Math.max(cols * head.h - 1, ...tiles.map((t) => t.id));
      const count = Math.ceil((max + 1) / cols) * cols - 1;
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
  <div class="grid" class:cells={!!head} style="grid-template-columns:{cols > 0 ? `repeat(${cols},minmax(0,1fr))` : 'repeat(auto-fill,minmax(78px,1fr))'};--rows:{head?.h ?? 1}">
    {#if head}
      <button type="button" class="tile title" aria-label="{head.title}: tap for settings, drag to move" onpointerdown={head.move}>
        <span class="n">≡{#if head.mark}<i>{head.mark}</i>{/if}</span><span class="l" class:long={head.title.length > 8}>{head.title}</span>
      </button>
    {/if}
    {#each slots as t (t.id)}
      <button type="button" class="tile {t.state ?? ''} {t.label ? '' : 'emp'}" style={t.swatch ? `border-top:4px solid ${t.swatch}` : ''}
        onclick={() => onTap(t.id, !t.label)} use:swipeTile={() => swipe?.(t, !t.label) ?? null}>
        <span class="n">{t.id}</span>{#if t.phaser}<span class="ph" title="Holds a phaser">∿</span>{/if}<span class="l">{t.label}</span>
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
  .grid.cells { gap: 3px; grid-auto-rows: calc((100cqh - 6px - (var(--rows) - 1) * 3px) / var(--rows)); }
  .grid.cells .tile { height: auto; scroll-snap-align: start; }
  .grid.cells .title { padding-right: 2px; }
  /* Stored objects stand out from the slab: lighter fill, brighter label. */
  .grid.cells .tile:not(.emp):not(.sel):not(.run):not(.title) { background: #262626; border-color: #404040; color: var(--bright); }
  .grid.cells .tile.run { background: #1b261d; }
  /* Empty slots: a faint outline and number, clearly behind the stored objects. */
  .grid.cells .tile.emp { background: none; border-color: #1f1f1f; opacity: 1; }
  .grid.cells .tile.emp .n { color: #4d4d4d; }
  .title { position: sticky; top: 0; z-index: 1; background: #1a1a1a; border-color: #1a1a1a; cursor: grab; touch-action: none; }
  .title .n { font-family: inherit; font-size: 12px; line-height: 1; color: #8f8f8f; display: flex; justify-content: space-between; }
  .title .n i { font: 9px var(--mono); font-style: normal; color: var(--dim); }
  .title .l { color: var(--bright); font-weight: 600; }
  .title .l.long { font-size: 9.5px; letter-spacing: -.4px; }
  .ph { position: absolute; top: 2px; right: 4px; color: var(--phaser); font-size: 12px; line-height: 1; }
</style>
