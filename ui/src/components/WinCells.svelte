<script lang="ts">
  // Tells a window body its size in grid cells and the screen's cell size,
  // so it can pick its layout by cells (lib/winSize layoutPx).
  import { setContext, type Snippet } from 'svelte';
  import { CELLS_KEY, type Cells } from '../lib/winSize';
  let { w, h, cols, cw, ch, zoom, children }: Cells & { children: Snippet } = $props();
  setContext<Cells>(CELLS_KEY, { get w() { return w; }, get h() { return h; }, get cols() { return cols; }, get cw() { return cw; }, get ch() { return ch; }, get zoom() { return zoom; } });
</script>

{@render children()}
