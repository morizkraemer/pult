<script lang="ts">
  // A pool window: numbered tiles, empty slots up to the next full row.
  import type { Tile } from '../lib/types';
  let { title, info = '', tiles, columns = 5, minSlots = 10, onTap, style = '', bare = false }:
    { title: string; info?: string; tiles: Tile[]; columns?: number; minSlots?: number; onTap: (id: number, empty: boolean) => void; style?: string; bare?: boolean } = $props();

  const slots = $derived.by(() => {
    const max = Math.max(minSlots, ...tiles.map((t) => t.id));
    const count = Math.ceil(max / columns) * columns;
    const byId = new Map(tiles.map((t) => [t.id, t]));
    return Array.from({ length: count }, (_, i) => byId.get(i + 1) ?? { id: i + 1, label: '' });
  });
</script>

{#snippet grid()}
  <div class="grid" style="grid-template-columns:repeat({columns},minmax(0,1fr))">
    {#each slots as t (t.id)}
      <button type="button" class="tile {t.state ?? ''} {t.label ? '' : 'emp'}" style={t.swatch ? `border-top:4px solid ${t.swatch}` : ''}
        onclick={() => onTap(t.id, !t.label)}>
        <span class="n">{t.id}</span><span class="l">{t.label}</span>
      </button>
    {/each}
  </div>
{/snippet}

{#if bare}
  {@render grid()}
{:else}
<section class="win" {style} aria-label={title}>
  <div class="wt"><b>{title}</b><span>{info}</span></div>
  <div class="wb">{@render grid()}</div>
</section>
{/if}

<style>
  .grid { display: grid; gap: 2px; padding: 3px; }
  .grid .tile { height: 54px; }
</style>
