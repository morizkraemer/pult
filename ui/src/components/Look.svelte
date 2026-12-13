<script lang="ts">
  // An appearance drawn behind a tile's text (MA3: background, then image, then label).
  // Fills its positioned parent.
  import { cssColor, modeCss, symbolOf, symbolUrl, transformCss, type Appearance } from '../lib/appearance';
  // below: room kept free under a fitted image (Bar, Center) for the name, as on MA3 tiles.
  let { look, inset = 0, below = 0 }: { look: Appearance; inset?: number; below?: number } = $props();
  const fit = $derived((look.image_mode ?? 'bar') === 'bar' || look.image_mode === 'center');
  const box = $derived(fit && below ? `${inset}px ${inset}px ${below}px ${inset}px` : `${inset}px`);
  const bg = $derived(cssColor(look.color));
  const sym = $derived(symbolOf(look.image));
  const tint = $derived(cssColor(look.image_color ?? '#ffffffff') ?? 'transparent');
</script>

<span class="look" style={bg ? `background:${bg}` : ''} aria-hidden="true">
  {#if sym}<span class="img" style="inset:{box};background:{tint};mask-image:{symbolUrl(sym.svg)};-webkit-mask-image:{symbolUrl(sym.svg)};{modeCss(look.image_mode)};{modeCss(look.image_mode).replaceAll('mask-', '-webkit-mask-')};{transformCss(look)}"></span>{/if}
</span>

<style>
  .look { position: absolute; inset: 0; pointer-events: none; overflow: hidden; }
  .img { position: absolute; }
</style>
