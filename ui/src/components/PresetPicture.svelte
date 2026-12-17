<script lang="ts">
  // A preset tile's picture (lib/presetPicture.ts), drawn as a disc behind the name like MA3.
  import type { Picture } from '../lib/presetPicture';
  // fill: the disc fills its box (list rows, menu tiles) instead of a pool tile's insets.
  let { pic, uid, fill = false }: { pic: Picture; uid: string; fill?: boolean } = $props();
  const clip = $derived(`pp-${uid}`);
</script>

<svg class="pic" class:fill viewBox="0 0 100 100" preserveAspectRatio="xMidYMid meet" aria-hidden="true">
  <defs><clipPath id={clip}><circle cx="50" cy="50" r="50" /></clipPath></defs>
  <g clip-path="url(#{clip})">
    <rect width="100" height="100" fill="#0d0d0d" />
    {#if pic.kind === 'dimmer'}
      <path d={pic.fill} fill="#f2f2f2" />
    {:else if pic.kind === 'color'}
      {#each pic.bands as c, i}<rect x={(i * 100) / pic.bands.length} width={100 / pic.bands.length + 0.6} height="100" fill={c} />{/each}
    {:else if pic.kind === 'gobo'}
      <!-- Slot pictures are light (white) on metal (black or see-through):
           multiply lights the open parts in the preset's colour. -->
      <g style="isolation:isolate"><rect width="100" height="100" fill={pic.tint} /><image href={pic.src} width="100" height="100" style="mix-blend-mode:multiply" /></g>
    {:else if pic.kind === 'path'}
      <path d={pic.d} class="ln" /><circle cx={pic.start[0]} cy={pic.start[1]} r="6" class="dot" />
    {:else}
      <path d={pic.d} class="ln" />
    {/if}
  </g>
  <circle cx="50" cy="50" r="49.5" class="rim" />
</svg>

<style>
  .pic { position: absolute; inset: 4px 12px; width: calc(100% - 24px); height: calc(100% - 8px); pointer-events: none; }
  /* Small cell: the disc sits above the one-line name. */
  @container (height < 56px) { .pic { inset: 3px 6px 13px; width: calc(100% - 12px); height: calc(100% - 16px); } }
  .pic.fill { inset: 0; width: 100%; height: 100%; }
  .ln { fill: none; stroke: var(--phaser, #b08ae0); stroke-width: 6; stroke-linejoin: round; stroke-linecap: round; }
  .dot { fill: #fff; }
  .rim { fill: none; stroke: rgba(255, 255, 255, .18); stroke-width: 1; vector-effect: non-scaling-stroke; }
</style>
