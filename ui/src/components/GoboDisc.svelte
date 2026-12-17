<script lang="ts">
  // A wheel slot's picture (gobo) as a small lit disc: light parts white
  // (or `tint`), metal dark. Used in the calculator's channel sets and
  // the encoder's function list.
  let { src, tint = '#ffffff', size = 22 }: { src: string; tint?: string; size?: number } = $props();
</script>

<span class="gd" style="width:{size}px;height:{size}px;background:{tint}" aria-hidden="true"><img {src} alt="" draggable="false" /></span>

<style>
  .gd { display: inline-block; flex: none; border-radius: 50%; overflow: hidden; isolation: isolate; box-shadow: 0 0 0 1px rgba(255, 255, 255, .18); vertical-align: middle; }
  .gd img { display: block; width: 100%; height: 100%; mix-blend-mode: multiply; }
</style>
