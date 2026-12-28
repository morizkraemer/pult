<script lang="ts">
  // MA3 Selection Grid Tool Bar. Each icon draws what the boxes will do; `cols` keys per row, all in one row when the window is wide enough.
  import type { ToolId } from '../lib/gridTools';
  import type { IconName } from '../lib/icons';
  import Icon from './Icon.svelte';

  let { cols = 17, disabled = false, onrun, onfrom }: {
    cols?: number; disabled?: boolean; onrun: (t: ToolId) => void; onfrom: (at: DOMRect) => void;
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
    <Icon n={i} size={23} /><span>{name}{#if i === 'gridFrom'}&nbsp;<Icon n="down" size={11} />{/if}</span></button>
{/snippet}
<div class="tb" class:one={cols === 17} style="grid-template-columns:repeat({cols}, minmax(0, 1fr))">
  {@render key('From', 'Take the places from a layout or the 3D window', 'gridFrom', (e) => onfrom((e.currentTarget as HTMLElement).getBoundingClientRect()))}
  {#each T as g, n (n)}{#each g as t, j (t.id)}<span class="w" class:first={j === 0}>{@render key(t.name, t.tip, t.i, () => onrun(t.id))}</span>{/each}{/each}
</div>

<style>
  .tb { flex: 1; min-width: 0; display: grid; gap: 2px; }
  .w { display: flex; min-width: 0; } .w > :global(.k) { flex: 1; min-width: 0; }
  .one .first { padding-left: 3px; }
  .k { height: 42px; padding: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 1px; }
  .k span { font-size: 10.5px; line-height: 12px; white-space: nowrap; }
</style>
