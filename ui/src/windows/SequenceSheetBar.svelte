<script lang="ts">
  // Title bar of the Sequence sheet: Values (right side, with the panel icon)
  // shows or hides the selected cue's Lines / Content / Cue settings panel
  // (window setting `lines`, kept with the window). Sequence settings sit
  // above the cue list.
  import { screens } from '../lib/screen.svelte';
  import type { WindowSpec } from '../lib/layout';

  let { win }: { win?: WindowSpec } = $props();
  const side = $derived(win?.settings?.lines !== false);
  const listOnly = $derived(win?.settings?.panels === 'list');
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="ssb" onpointerdown={(e) => e.stopPropagation()}>
  {#if !listOnly}
    <button type="button" class="tile c sp" class:sel={side} aria-pressed={side} title="Show or hide the selected cue's Lines, Content and Cue settings"
      onclick={() => win && screens.setWindowSettings(win.id, { lines: !side })}>
      <svg viewBox="0 0 16 16" aria-hidden="true"><rect x="1.5" y="2.5" width="13" height="11" rx="1" /><line x1="10" y1="2.5" x2="10" y2="13.5" />{#if side}<rect class="fill" x="10" y="2.5" width="4.5" height="11" />{/if}</svg>Values</button>
  {/if}
</div>

<style>
  .ssb { display: flex; gap: 2px; height: 20px; align-items: stretch; margin-left: auto; padding-right: 4px; }
  .ssb .tile { padding: 0 10px; font-size: 12px; min-height: 0; }
  .sp { flex-direction: row; gap: 5px; }
  .sp svg { width: 14px; height: 14px; fill: none; stroke: currentColor; }
  .sp .fill { fill: currentColor; stroke: none; opacity: .5; }
</style>
