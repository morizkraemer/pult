<script lang="ts">
  // Title bar of the Sequence sheet: Values (right side, with the panel icon)
  // shows or hides the selected cue's Lines / Content / Cue settings panel
  // (window setting `lines`, kept with the window). Sequence settings sit
  // above the cue list.
  import { screens } from '../lib/screen.svelte';
  import type { WindowSpec } from '../lib/layout';
  import Icon from '../components/Icon.svelte';

  let { win }: { win?: WindowSpec } = $props();
  const side = $derived(win?.settings?.lines !== false);
  const listOnly = $derived(win?.settings?.panels === 'list');
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="ssb" onpointerdown={(e) => e.stopPropagation()}>
  {#if !listOnly}
    <button type="button" class="tile c sp" class:sel={side} aria-pressed={side} title="Show or hide the selected cue's Lines, Content and Cue settings"
      onclick={() => win && screens.setWindowSettings(win.id, { lines: !side })}>
      <Icon n="panel" size={16} />Values</button>
  {/if}
</div>

<style>
  .ssb { display: flex; gap: 2px; height: 20px; align-items: stretch; margin-left: auto; padding-right: 4px; }
  .ssb .tile { padding: 0 10px; font-size: 12px; min-height: 0; }
  .sp { flex-direction: row; gap: 5px; }
</style>
