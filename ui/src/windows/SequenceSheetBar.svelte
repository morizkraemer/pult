<script lang="ts">
  // Title bar of the Sequence sheet: Lines turns the cue lines editor on or off
  // (window setting `lines`, kept with the window); Settings opens the sequence
  // settings pop-up of the sequence the sheet shows (MA3: Settings in the top bar).
  // Cue settings shows when the window is too small for the Cue settings row.
  import { screens } from '../lib/screen.svelte';
  import { ui } from '../lib/ui.svelte';
  import type { WindowSpec } from '../lib/layout';
  import { seqSheet } from '../lib/seqSheet.svelte';

  let { win }: { win?: WindowSpec } = $props();
  const lines = $derived(win?.settings?.lines !== false);
  const listOnly = $derived(win?.settings?.panels === 'list');
  const id = $derived(typeof win?.settings?.sequence === 'number' ? win.settings.sequence : ui.selectedSequence);
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="ssb" onpointerdown={(e) => e.stopPropagation()}>
  {#if !listOnly && !win?.settings?.view}
    <button type="button" class="tile c" class:sel={lines} aria-pressed={lines} title="Show or hide the cue lines editor"
      onclick={() => win && screens.setWindowSettings(win.id, { lines: !lines })}>Lines</button>
  {/if}
  {#if win && seqSheet.noRow[win.id] && !win.settings?.view}
    <button type="button" class="tile c" title="Settings of the selected cue (the window is too small for the Cue settings row)"
      onclick={() => win && (seqSheet.open = win.id)}>Cue settings</button>
  {/if}
  <button type="button" class="tile c" disabled={id == null} title="Sequence settings (Edit Sequence {id ?? ''})"
    onclick={() => id != null && (screens.popup = { kind: 'sequence', id })}>Settings</button>
</div>

<style>
  .ssb { display: flex; gap: 2px; height: 20px; align-items: stretch; margin-left: 6px; }
  .ssb .tile { padding: 0 10px; font-size: 12px; min-height: 0; }
  .ssb .tile:disabled { opacity: .35; }
</style>
