<script lang="ts">
  // Output configuration, first block: the switch by hand. Kept on this
  // pultd, not in the show; acts at once.
  import { outputSwitch } from '../lib/outputSwitch.svelte';
</script>

<div class="head"><b>Output</b><span class="dim">Art-Net and sACN together; kept on this machine, not in the show</span></div>
<div class="row">
  <span class="l">{outputSwitch.on ? 'Sending Art-Net and sACN' : 'Output is off'}</span>
  {#if outputSwitch.on}
    <button type="button" class="tile c now" onclick={() => outputSwitch.turnOff()}>Turn off</button>
  {:else}
    <button type="button" class="tile c now on" onclick={() => outputSwitch.ask()}>Turn on …</button>
  {/if}
</div>

<style>
  .head { display: flex; gap: 10px; align-items: baseline; padding: 8px 8px 4px; font-size: 11px; }
  .head b { color: #d6d6d6; font-size: 12px; }
  .row { display: flex; flex-wrap: wrap; align-items: center; gap: 6px 10px; padding: 0 8px 6px; font-size: 12px; }
  .now { height: 44px; padding: 0 14px; margin-left: auto; color: #e06c6c; }
  .now.on { color: #8fdc8f; border-color: #3e7d3e; }
</style>
