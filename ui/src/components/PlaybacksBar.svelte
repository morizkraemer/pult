<script lang="ts">
  // Title bar of a Playbacks window: page selector; Setup on the right.
  import PageSelector from './PageSelector.svelte';
  import ExecSetupToggle from './ExecSetupToggle.svelte';
</script>

<div class="pb"><PageSelector /><ExecSetupToggle /></div>

<style>
  .pb { flex: 1; display: flex; align-items: center; min-width: 0; }
  .pb :global(.es) { margin-left: auto; margin-right: 4px; }
</style>
