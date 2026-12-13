<script lang="ts">
  // An appearance inside SVG (Layout view elements): background, then the symbol,
  // clipped to the element's box or circle. `below` keeps room for the name under
  // a fitted image (Bar, Center), as on pool tiles.
  import { cssColor, svgPlace, symbolOf, type Appearance } from '../lib/appearance';
  let { look, x, y, w, h, round = false, below = 0, rx = 0, uid }: { look: Appearance; x: number; y: number; w: number; h: number; round?: boolean; below?: number; rx?: number; uid: string } = $props();
  const bg = $derived(cssColor(look.color));
  const sym = $derived(symbolOf(look.image));
  const tint = $derived(cssColor(look.image_color ?? '#ffffffff') ?? 'transparent');
  const fit = $derived((look.image_mode ?? 'bar') === 'bar' || look.image_mode === 'center');
  const pad = $derived(Math.min(w, h) * 0.06);
  const box = $derived(fit ? { x: x + pad, y: y + pad, w: w - 2 * pad, h: Math.max(0.1, h - 2 * pad - below) } : { x, y, w, h });
  const id = $derived(`lk-${uid.replace(/[^a-z0-9-]/gi, '')}`);
</script>

<defs><clipPath id={id}>{#if round}<circle cx={x + w / 2} cy={y + h / 2} r={Math.min(w, h) / 2} />{:else}<rect {x} {y} width={w} height={h} {rx} />{/if}</clipPath></defs>
<g clip-path="url(#{id})" pointer-events="none">
  {#if bg}{#if round}<circle cx={x + w / 2} cy={y + h / 2} r={Math.min(w, h) / 2} fill={bg} />{:else}<rect {x} {y} width={w} height={h} {rx} fill={bg} />{/if}{/if}
  {#if sym}
    <g style="color:{tint}" fill="currentColor">
      {#each svgPlace(look, box.x, box.y, box.w, box.h) as t, i (i)}<g transform={t}>{@html sym.svg}</g>{/each}
    </g>
  {/if}
</g>
