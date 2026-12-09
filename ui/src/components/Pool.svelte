<script lang="ts">
  import { scrollbar } from '../lib/scrollbar';
  // A pool window: numbered tiles, empty slots up to the next full row.
  import type { Tile } from '../lib/types';
  import { swipeTile, type SwipeTarget } from '../lib/swipey.svelte';
  // columns 0 = as many as fit; showEmpty false = only stored objects.
  // swipe: the tile's object for Swipey commands (hold or drag out); none = no Swipey.
  let { title, info = '', tiles, columns = 5, minSlots = 10, onTap, swipe, style = '', bare = false, showEmpty = true }:
    { title: string; info?: string; tiles: Tile[]; columns?: number; minSlots?: number; onTap: (id: number, empty: boolean) => void;
      swipe?: (t: Tile, empty: boolean) => SwipeTarget | null; style?: string; bare?: boolean; showEmpty?: boolean } = $props();

  const slots = $derived.by(() => {
    if (!showEmpty) return [...tiles].sort((a, b) => a.id - b.id);
    const max = Math.max(minSlots, ...tiles.map((t) => t.id));
    const count = columns > 0 ? Math.ceil(max / columns) * columns : max;
    const byId = new Map(tiles.map((t) => [t.id, t]));
    return Array.from({ length: count }, (_, i) => byId.get(i + 1) ?? { id: i + 1, label: '' });
  });
</script>

{#snippet grid()}
  <div class="grid" style="grid-template-columns:{columns > 0 ? `repeat(${columns},minmax(0,1fr))` : 'repeat(auto-fill,minmax(78px,1fr))'}">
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
  .ph { position: absolute; top: 2px; right: 4px; color: var(--phaser); font-size: 12px; line-height: 1; }
</style>
