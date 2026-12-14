<script lang="ts">
  // Setup key: executor setup mode. While on, tapping any executor (fader,
  // knob, key, label) opens its settings, so touch screens reach the Assign
  // menu without a right-click (holding a label still works too).
  import { ui } from '../lib/ui.svelte';
  import { rights } from '../lib/rights.svelte';
  let { size = 'bar' }: { size?: 'bar' | 'fill' } = $props();
</script>

{#if rights.canProgram}
  <button type="button" class="tile c es sz-{size}" class:sel={ui.execSetup} aria-pressed={ui.execSetup}
    title="Executor settings: tap an executor to edit it" onpointerdown={(e) => e.stopPropagation()}
    onclick={() => (ui.execSetup = !ui.execSetup)}>
    Setup
  </button>
{/if}

<style>
  .es { display: flex; align-items: center; justify-content: center; gap: 4px; padding: 0 6px; }
  .es.sel { color: var(--sel); }
  .sz-bar { height: 20px; min-height: 0; font-size: 11px; padding: 0 8px; margin-left: 4px; }
  .sz-fill { height: 100%; font-size: 11px; }
</style>
