<script lang="ts">
  // MA3 Selection Grid Tool Bar. Each icon draws what the boxes will do; one row in large windows.
  import type { ToolId } from '../lib/gridTools';
  import type { IconName } from '../lib/icons';
  import Icon from './Icon.svelte';

  let { size = 'large', disabled = false, onrun, onfrom }: {
    size?: 'large' | 'medium' | 'small'; disabled?: boolean; onrun: (t: ToolId) => void; onfrom: (at: DOMRect) => void;
  } = $props();
  const T: { id: ToolId; name: string; tip: string; i: IconName }[][] = [
    [
      { id: 'byId', name: 'By ID', tip: 'One line by fixture ID', i: 'gridById' },
      { id: 'rows', name: 'By row', tip: 'One line, reading left to right, then down', i: 'gridByRow' },
      { id: 'cols', name: 'By col', tip: 'One line, reading down, then left to right', i: 'gridByCol' },
    ],
    [
      { id: 'gaps', name: 'Gaps', tip: 'Close empty columns, rows and layers', i: 'gridGaps' },
      { id: 'offset', name: 'To 0 / 0', tip: 'Move the block to 0 / 0', i: 'gridOrigin' },
    ],
    [
      { id: 'left', name: 'Left', tip: 'Align every row left', i: 'gridLeft' },
      { id: 'centre', name: 'Center', tip: 'Center every row', i: 'gridCentre' },
      { id: 'right', name: 'Right', tip: 'Align every row right', i: 'gridRight' },
    ],
    [
      { id: 'swap', name: 'Swap', tip: 'Transpose: rows become columns', i: 'gridSwap' },
      { id: 'ccw', name: 'Turn L', tip: 'Rotate 90° left', i: 'gridTurnL' },
      { id: 'cw', name: 'Turn R', tip: 'Rotate 90° right', i: 'gridTurnR' },
      { id: 'mirrorX', name: 'Flip X', tip: 'Mirror left to right', i: 'gridFlipX' },
      { id: 'mirrorY', name: 'Flip Y', tip: 'Mirror top to bottom', i: 'gridFlipY' },
    ],
    [
      { id: 'spread', name: 'Double', tip: 'Double the X spacing', i: 'gridDouble' },
      { id: 'squeeze', name: 'Halve', tip: 'Halve the X spacing', i: 'gridHalve' },
      { id: 'symmetrical', name: 'Symm.', tip: 'Make the grid symmetrical', i: 'gridSymm' },
    ],
  ];
</script>

{#snippet key(name: string, tip: string, i: IconName, run: (e: MouseEvent) => void)}
  <button type="button" class="tile c k" title={tip} aria-label={tip} {disabled} onclick={run}>
    <Icon n={i} size={size === 'small' ? 23 : 28} /><span>{name}{#if i === 'gridFrom'}&nbsp;<Icon n="down" size={11} />{/if}</span></button>
{/snippet}
<div class="tb {size}">
  {@render key('From', 'Take the places from a layout or the 3D window', 'gridFrom', (e) => onfrom((e.currentTarget as HTMLElement).getBoundingClientRect()))}
  {#each T as g, n (n)}{#each g as t, j (t.id)}<span class="w" class:first={j === 0}>{@render key(t.name, t.tip, t.i, () => onrun(t.id))}</span>{/each}{/each}
</div>

<style>
  .tb { display: flex; gap: 2px; padding: 3px; border-bottom: 1px solid var(--line); background: var(--win); }
  .tb > :global(.k), .w { flex: 1 1 0; min-width: 0; }
  .w { display: flex; } .w > :global(.k) { flex: 1; min-width: 0; }
  .large .first { margin-left: 5px; }
  .k { height: 54px; padding: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 3px; }
  .k span { font-size: 11px; line-height: 13px; white-space: nowrap; }
  .medium, .small { display: grid; grid-template-columns: repeat(9, 1fr); }
  .small { grid-template-columns: repeat(6, 1fr); }
  .small .k { height: 39px; gap: 0; } .small .k span { font-size: 10px; line-height: 12px; }
</style>
