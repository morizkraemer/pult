<script lang="ts">
  // One icon from lib/icons.ts, in the colour of the text around it. Without
  // `size` it follows the font size, so it sits in a line of text. `accent` colours
  // the icon's coloured part; without it (or a --acc around it) the icon is one colour.
  import { ICONS, type IconName } from '../lib/icons';
  let { n, size, accent }: { n: IconName; size?: number | string; accent?: string } = $props();
  const s = $derived(size === undefined ? '1.35em' : typeof size === 'number' ? `${size}px` : size);
</script>

<svg class="icon" viewBox="0 0 24 24" style:width={s} style:height={s} style:--acc={accent} aria-hidden="true">{@html ICONS[n]}</svg>

<style>
  .icon { display: inline-block; flex: none; vertical-align: -.3em; fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
</style>
