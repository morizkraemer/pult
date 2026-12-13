<script lang="ts">
  // Title bar of the Sequence sheet: Settings opens the sequence settings
  // pop-up of the sequence the sheet shows (MA3: Settings in the sheet's top bar).
  import { screens } from '../lib/screen.svelte';
  import { ui } from '../lib/ui.svelte';
  import type { WindowSpec } from '../lib/layout';

  let { win }: { win?: WindowSpec } = $props();
  const id = $derived(typeof win?.settings?.sequence === 'number' ? win.settings.sequence : ui.selectedSequence);
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="ssb" onpointerdown={(e) => e.stopPropagation()}>
  <button type="button" class="tile c" disabled={id == null} title="Sequence settings (Edit Sequence {id ?? ''})"
    onclick={() => id != null && (screens.popup = { kind: 'sequence', id })}>Settings</button>
</div>

<style>
  .ssb { display: flex; height: 20px; align-items: stretch; margin-left: 6px; }
  .ssb .tile { padding: 0 10px; font-size: 12px; min-height: 0; }
  .ssb .tile:disabled { opacity: .35; }
</style>
