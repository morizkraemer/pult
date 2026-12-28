<script lang="ts">
  // MA3 Align Bar window: one row when wide and flat, else modes above transitions.
  import AlignBar from '../components/AlignBar.svelte';
  import { cellsContext, layoutPx } from '../lib/winSize';

  let W = $state(0), H = $state(0);
  const cells = cellsContext();
  const px = $derived(layoutPx(cells, W, H));
</script>

<div class="w" bind:clientWidth={W} bind:clientHeight={H}><AlignBar rows={px.h < 60 || (px.w >= 470 && px.h < 130) ? 1 : 2} /></div>

<style>
  .w { height: 100%; padding: 3px; }
</style>
