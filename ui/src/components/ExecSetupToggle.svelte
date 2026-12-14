<script lang="ts">
  // Gear key: executor setup mode. While on, tapping any executor (fader,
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
    <svg viewBox="0 0 24 24" aria-hidden="true"><path fill-rule="evenodd" d="M19.14 12.94c.04-.3.06-.61.06-.94 0-.32-.02-.64-.07-.94l2.03-1.58a.49.49 0 0 0 .12-.61l-1.92-3.32a.49.49 0 0 0-.59-.22l-2.39.96c-.5-.38-1.03-.7-1.62-.94l-.36-2.54a.48.48 0 0 0-.48-.41h-3.84c-.24 0-.43.17-.47.41l-.36 2.54c-.59.24-1.13.57-1.62.94l-2.39-.96a.49.49 0 0 0-.59.22L2.74 8.87c-.12.21-.08.47.12.61l2.03 1.58c-.05.3-.09.63-.09.94s.02.64.07.94l-2.03 1.58a.49.49 0 0 0-.12.61l1.92 3.32c.12.22.37.29.59.22l2.39-.96c.5.38 1.03.7 1.62.94l.36 2.54c.05.24.24.41.48.41h3.84c.24 0 .44-.17.47-.41l.36-2.54c.59-.24 1.13-.56 1.62-.94l2.39.96c.22.08.47 0 .59-.22l1.92-3.32c.12-.22.07-.47-.12-.61l-2.01-1.58ZM12 15.6a3.6 3.6 0 1 1 0-7.2 3.6 3.6 0 0 1 0 7.2Z"/></svg>
    {#if size === 'fill'}<span>Setup</span>{/if}
  </button>
{/if}

<style>
  .es { display: flex; align-items: center; justify-content: center; gap: 4px; padding: 0 6px; }
  .es svg { width: 14px; height: 14px; fill: currentColor; }
  .es.sel { color: var(--sel); }
  .sz-bar { height: 20px; min-height: 0; width: 28px; margin-left: 4px; }
  .sz-fill { height: 100%; font-size: 11px; }
</style>
