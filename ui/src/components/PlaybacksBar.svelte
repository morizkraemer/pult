<script lang="ts">
  // Title bar of a Playbacks window: page selector and the setup gear.
  import PageSelector from './PageSelector.svelte';
  import ExecSetupToggle from './ExecSetupToggle.svelte';
</script>

<div class="pb"><PageSelector /><ExecSetupToggle /></div>

<style>
  .pb { display: flex; align-items: center; min-width: 0; }
</style>
