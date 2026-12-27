<script lang="ts">
  // MA3 Selection Grid Tool Bar. One key per tool, in groups that stay together when the row wraps.
  import { mdiEyeOutline, mdiAlignHorizontalCenter, mdiAlignHorizontalLeft, mdiAlignHorizontalRight, mdiArrowCollapseHorizontal, mdiArrowExpandHorizontal, mdiArrowTopLeft, mdiFlipHorizontal, mdiFlipVertical, mdiPin, mdiCubeScan, mdiRotateLeft, mdiRotateRight, mdiSetCenter, mdiSortNumericAscending, mdiSwapHorizontal, mdiTableColumn, mdiTableRow, mdiUnfoldLessVertical } from '@mdi/js';
  import type { ToolId } from '../lib/gridTools';

  let { small = false, disabled = false, canKeep = false, mx = true, onmx, onrun, onfrom, onkeep }: {
    small?: boolean; disabled?: boolean; canKeep?: boolean; mx?: boolean;
    onrun: (t: ToolId) => void; onfrom: (at: DOMRect) => void; onkeep: () => void; onmx: () => void;
  } = $props();
  const GROUPS: { name: string; tools: [ToolId, string, string, string][] }[] = [
    { name: 'One line', tools: [['byId', 'By ID', mdiSortNumericAscending, 'One line by fixture ID'], ['rows', 'By row', mdiTableRow, 'One line, reading left to right, then top to bottom'], ['cols', 'By col', mdiTableColumn, 'One line, reading top to bottom, then left to right']] },
    { name: 'Tidy', tools: [['gaps', 'Gaps', mdiUnfoldLessVertical, 'Remove gaps'], ['offset', 'To 0 / 0', mdiArrowTopLeft, 'Remove the offset to the origin']] },
    { name: 'Align', tools: [['left', 'Left', mdiAlignHorizontalLeft, 'Align rows left'], ['centre', 'Center', mdiAlignHorizontalCenter, 'Align rows to the center'], ['right', 'Right', mdiAlignHorizontalRight, 'Align rows right']] },
    { name: 'Turn', tools: [['swap', 'X ↔ Y', mdiSwapHorizontal, 'Transpose: rows become columns'], ['cw', '90°', mdiRotateRight, 'Rotate 90° right'], ['ccw', '90°', mdiRotateLeft, 'Rotate 90° left'], ['mirrorX', 'Mirror', mdiFlipHorizontal, 'Mirror left / right'], ['mirrorY', 'Mirror', mdiFlipVertical, 'Mirror top / bottom']] },
    { name: 'Spacing', tools: [['spread', '× 2', mdiArrowExpandHorizontal, 'Double the X spacing'], ['squeeze', '÷ 2', mdiArrowCollapseHorizontal, 'Halve the X spacing'], ['symmetrical', 'Symm', mdiSetCenter, 'Make the grid symmetrical']] },
  ];
</script>

{#snippet key(label: string, icon: string, tip: string, run: (e: MouseEvent) => void, off: boolean)}
  <button type="button" class="tile c k" title={tip} aria-label={tip} disabled={off} onclick={run}><svg viewBox="0 0 24 24" aria-hidden="true"><path d={icon} /></svg><span>{label}</span></button>
{/snippet}
<div class="tb" class:small>
  <div class="g">{@render key('From ▾', mdiCubeScan, 'Take the places from a layout or the 3D window', (e) => onfrom((e.currentTarget as HTMLElement).getBoundingClientRect()), disabled)}</div>
  {#each GROUPS as g (g.name)}
    <div class="g" role="group" aria-label={g.name}>{#each g.tools as [id, label, icon, tip] (id)}{@render key(label, icon, tip, () => onrun(id), disabled)}{/each}</div>
  {/each}
  <div class="g"><button type="button" class="tile c k" class:sel={mx} aria-pressed={mx} title="MAtricks view: draw the boxes where MAtricks put them" onclick={onmx}><svg viewBox="0 0 24 24" aria-hidden="true"><path d={mdiEyeOutline} /></svg><span>MAtr.</span></button>{@render key('Keep', mdiPin, 'Use the MAtricks places as the real ones and reset MAtricks', onkeep, disabled || !canKeep)}</div>
</div>

<style>
  .tb { display: flex; gap: 2px; padding: 3px; border-bottom: 1px solid var(--line); background: var(--win); }
  .g { display: contents; }
  .g + .g > :global(.k:first-child) { margin-left: 4px; }
  .k { flex: 1 1 36px; min-width: 36px; max-width: 52px; height: 44px; padding: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 1px; }
  .k svg { width: 20px; height: 20px; fill: currentColor; flex: none; }
  .k span { font-size: 10px; line-height: 12px; white-space: nowrap; }
  .small { flex-wrap: wrap; }
  .small .g + .g > :global(.k:first-child) { margin-left: 0; }
  .small .k { flex: 0 0 44px; height: 38px; }
  .small .k svg { width: 17px; height: 17px; }
  .small .k span { font-size: 9px; line-height: 10px; }
</style>
