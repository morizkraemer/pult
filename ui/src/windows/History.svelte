<script lang="ts">
  import { ui } from '../lib/ui.svelte';
</script>

<div class="hist m">
  {#each ui.history as h}<button type="button" onclick={() => (ui.line = h)}>{h}</button>{:else}<p class="dim">Commands you run show here. Tap one to put it back on the command line.</p>{/each}
</div>

<style>
  .hist { display: flex; flex-direction: column; }
  button { text-align: left; background: none; border: 0; border-bottom: 1px solid #1f1f1f; padding: 6px 8px; font-size: 12px; color: var(--text); }
  p { margin: 8px; font-family: system-ui, sans-serif; }
</style>
