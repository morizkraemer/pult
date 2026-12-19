<script lang="ts">
  // Title bar of the Fixture sheet: one key that unfolds every fixture's
  // cells (sub-fixtures) or folds them all again. Only when the show has
  // fixtures with cells and the window doesn't hide them.
  import { engine } from '../lib/engine.svelte';
  import { screens } from '../lib/screen.svelte';
  import { withCells } from '../lib/fixtureId';
  import { readOpen } from '../lib/fold';
  import type { WindowSpec } from '../lib/layout';

  let { win }: { win?: WindowSpec } = $props();
  const show = $derived(engine.show);
  const any = $derived(!!show && show.fixtures.some((f) => withCells(show, f.id).length > 1));
  const open = $derived(readOpen(win?.settings?.open));
  // Anything unfolded: the key folds; nothing unfolded: it unfolds all.
  const some = $derived(open === 'all' || open.size > 0);
  const stop = (e: Event) => e.stopPropagation();
</script>

{#if any && win?.settings?.cells !== 'hide'}
  <div class="fsb" onpointerdown={stop} role="group" aria-label="Sub-fixtures">
    <button type="button" class="tile c" onclick={() => win && screens.setWindowSettings(win.id, { open: some ? '' : 'all' })}
      title={some ? 'Fold all sub-fixtures' : 'Unfold all sub-fixtures'}>{(win?.w ?? 0) >= 6 ? (some ? 'Fold all' : 'Unfold all') : (some ? 'Fold' : 'Unfold')}</button>
  </div>
{/if}

<style>
  .fsb { display: flex; gap: 2px; height: 20px; min-width: 0; align-items: stretch; }
  .fsb .tile { padding: 0 8px; font-size: 12px; min-height: 0; white-space: nowrap; }
</style>
