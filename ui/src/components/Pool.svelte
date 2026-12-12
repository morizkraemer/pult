<script lang="ts">
  import { scrollbar } from '../lib/scrollbar';
  // A pool window: numbered tiles, empty slots up to the next full row.
  import type { Tile } from '../lib/types';
  import { swipeTile, type SwipeTarget } from '../lib/swipey.svelte';
  import type { PoolHead } from '../lib/layout';
  import type { Snippet } from 'svelte';
  const MAX_ID = 9999;
  // columns 0 = as many as fit; showEmpty false = only stored objects.
  // swipe: the tile's object for Swipey commands (hold or drag out); none = no Swipey.
  let { title, info = '', tiles, columns = 5, minSlots = 10, onTap, swipe, style = '', bare = false, showEmpty = true, fixed = false, head, extra, picture }:
    { title: string; info?: string; tiles: Tile[]; columns?: number; minSlots?: number; onTap: (id: number, empty: boolean) => void;
      swipe?: (t: Tile, empty: boolean) => SwipeTarget | null; style?: string; bare?: boolean; showEmpty?: boolean;
      /** A built-in set nobody stores into (Forms): no extra empty rows to scroll into. */
      fixed?: boolean;
      /** Title tile in the first cell (MA3 pool title field): the window has no title bar and its objects are one screen grid cell each. */
      head?: PoolHead;
      /** Drawn in a stored tile's top right corner (a shape's curve, a page's running dot). */
      extra?: Snippet<[Tile]>;
      /** Drawn in the middle of a stored tile, behind its name (a preset's picture, MA3 pool object symbol). */
      picture?: Snippet<[Tile]> } = $props();

  // With a title tile the pool follows the screen grid: as many columns as the window has cells.
  // A fixed Columns setting is a maximum: objects never get narrower than one cell (a 1 wide pool is one column).
  const cols = $derived(head ? (columns > 0 ? Math.min(columns, head.w) : head.w) : columns);
  const oneRow = $derived(!!head && head.h === 1 && cols > 1);
  // Pools always scroll (MA3 pools run to 9999): with empty slots shown there is always at least one
  // more window of empty rows below the last stored object, and another is added as you scroll near the end.
  // With empty slots hidden the pool scrolls only when its stored objects do not fit.
  let more = $state(1);
  const slots = $derived.by(() => {
    if (!showEmpty) return [...tiles].sort((a, b) => a.id - b.id);
    if (head) {
      // One row high: the pinned title would hide the first slot of every later row, so each row keeps that cell free.
      const per = oneRow ? cols - 1 : cols;
      const max = Math.min(MAX_ID, Math.max(cols * head.h - 1, ...tiles.map((t) => t.id)) + (fixed ? 0 : per * head.h * more));
      const count = oneRow ? Math.ceil(max / per) * per : Math.ceil((max + 1) / cols) * cols - 1;
      const byId = new Map(tiles.map((t) => [t.id, t]));
      return Array.from({ length: count }, (_, i) => byId.get(i + 1) ?? { id: i + 1, label: '' });
    }
    const max = Math.max(minSlots, ...tiles.map((t) => t.id));
    const count = columns > 0 ? Math.ceil(max / columns) * columns : max;
    const byId = new Map(tiles.map((t) => [t.id, t]));
    return Array.from({ length: count }, (_, i) => byId.get(i + 1) ?? { id: i + 1, label: '' });
  });

  // Adds another window of empty rows once the scrolling window comes within one window of the end.
  function grow(node: HTMLElement) {
    const box = node.closest('.wb') as HTMLElement | null;
    if (!box) return;
    const check = () => { if (head && showEmpty && !fixed && box.scrollHeight - box.scrollTop - box.clientHeight < box.clientHeight) more += 1; };
    box.addEventListener('scroll', check, { passive: true });
    return { destroy: () => box.removeEventListener('scroll', check) };
  }
</script>

{#snippet grid()}
  <div use:grow class="grid" class:cells={!!head} style="grid-template-columns:{cols > 0 ? `repeat(${cols},minmax(0,1fr))` : 'repeat(auto-fill,minmax(78px,1fr))'};--rows:{head?.h ?? 1};--cols:{cols || 1}">
    {#if head}
      <button type="button" class="tile title" aria-label="{head.title}: tap for settings, drag to move" onpointerdown={head.move}>
        <span class="n">≡{#if head.mark}<i>{head.mark}</i>{/if}</span><span class="l" style="--ch:{Math.max(4, head.title.length)}">{head.title}</span>
      </button>
    {/if}
    {#each slots as t, i (t.id)}
      {#if oneRow && i > 0 && i % (cols - 1) === 0}<span aria-hidden="true"></span>{/if}
      <button type="button" class="tile {t.state ?? ''} {t.cls ?? ''} {t.label ? '' : 'emp'}" style={t.swatch ? `border-top:4px solid ${t.swatch}` : ''}
        onclick={() => onTap(t.id, !t.label)} use:swipeTile={() => swipe?.(t, !t.label) ?? null}>
        {#if picture && t.label}{@render picture(t)}{/if}<span class="n">{t.id}</span>{#if t.phaser || t.modes}<span class="ph">{#if t.phaser}<span title="Holds a phaser">∿</span>{/if}{#if t.modes}<i title="Preset mode {t.modes.mode}{t.modes.data ? `, also holds ${t.modes.data}` : ''} (U universal, G global, S selective)"><b>{t.modes.mode}</b>{t.modes.data}</i>{/if}</span>{/if}{#if extra && t.label}<span class="ex">{@render extra(t)}</span>{/if}<span class="l">{t.label}</span>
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
  /* MA3 structure: every cell (title, stored, empty) fills its screen grid cell edge to edge,
     with a 2 px line between cells and no padding inside the window. */
  .grid.cells { gap: 2px; padding: 0; --rh: calc((100cqh - (var(--rows) - 1) * 2px) / var(--rows)); grid-auto-rows: var(--rh); }
  .grid.cells .tile { height: auto; scroll-snap-align: start; border-radius: 0; }
  .grid.cells .tile:not(.emp):not(.sel):not(.run):not(.title) { background: #363636; border-color: #363636; color: var(--bright); }
  .grid.cells .tile.run { background: #1b261d; }
  .grid.cells .tile.emp { background: #141414; border-color: #141414; opacity: 1; }
  .grid.cells .tile.emp .n { color: #4d4d4d; }
  /* Names wrap onto a second line (MA3 pool objects do), breaking long words only when they must. */
  .grid.cells .tile:not(.title) .l { white-space: normal; overflow-wrap: anywhere; line-height: 1.15;
    display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; }
  /* The title is the pool's first cell, in the pool's colour, pinned while the pool scrolls. */
  .grid .tile.title { position: sticky; top: 0; z-index: 1; border: 0;
    background: var(--pool-c, #2b5278); padding: 6px 6px 5px 8px; cursor: grab; touch-action: none; }
  .title .n { font-family: inherit; font-size: 12px; line-height: 1; color: rgba(255, 255, 255, .7); display: flex; justify-content: space-between; }
  .title .n i { font: 9px var(--mono); font-style: normal; color: rgba(255, 255, 255, .7); }
  /* The name is as large as its cell allows (13 px at most), so long names shrink instead of being cut. */
  .title .l { color: #fff; font-weight: 700; letter-spacing: -.2px; text-overflow: clip;
    font-size: clamp(7px, calc((100cqw / var(--cols) - 17px) / (var(--ch) * .57)), 13px); }
  /* A tile with a picture (preset tiles): the name sits over the disc like MA3, wrapping only at spaces.
     The tile is its own size container so a small cell moves the name under the disc. */
  .tile:has(> :global(.pic)) { container-type: size; }
  .tile:has(> :global(.pic)) .n { position: relative; }
  .grid.cells .tile:not(.title):has(> :global(.pic)) .l { position: relative; text-align: center; font-weight: 600; color: #fff;
    text-shadow: 0 0 2px #000, 0 0 2px #000, 0 0 3px #000; align-self: stretch; margin: auto 0;
    font-size: clamp(9px, 20cqh, 13px); line-height: 1.05; overflow-wrap: normal; word-break: normal; overflow: hidden; }
  @container (height < 56px) {
    .grid.cells .tile:not(.title):has(> :global(.pic)) .l { margin: auto -3px 0; -webkit-line-clamp: 1; line-clamp: 1; white-space: nowrap; text-overflow: ellipsis; display: block; font-size: 9.5px; }
  }
  .ex { position: absolute; top: 3px; right: 4px; line-height: 0; }
  .ph { position: absolute; top: 2px; right: 4px; color: var(--phaser); font-size: 12px; line-height: 1; display: flex; gap: 3px; align-items: center; }
  .ph i { font: 9px var(--mono); font-style: normal; color: rgba(255, 255, 255, .45); letter-spacing: .5px; }
  .ph i b { font-weight: 400; color: rgba(255, 255, 255, .85); }
  /* A sequence with cues left out of date by a group or preset change. */
  .tile.ood::after { content: '!'; position: absolute; right: 0; bottom: 0; width: 0; height: 0;
    border-style: solid; border-width: 0 0 16px 16px; border-color: transparent transparent #e0a030 transparent;
    font: 700 9px/1 var(--mono, monospace); color: #111; text-indent: -7px; line-height: 26px; }
</style>
