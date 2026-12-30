<script lang="ts">
  // MA3 Selection Grid Tool Bar. Each icon draws what the boxes will do; `cols` keys per row, all in one row when the window is wide enough.
  import type { ToolId } from '../lib/gridTools';
  import type { IconName } from '../lib/icons';
  import Icon from './Icon.svelte';

  let { cols = 17, any, idle, onrun, onfrom }: {
    cols?: number; /** Something is selected. */ any: boolean; /** Tools that would change nothing now. */ idle: ReadonlySet<ToolId>; onrun: (t: ToolId) => void; /** Left out: no From key. */ onfrom?: (at: DOMRect) => void;
  } = $props();
  type Tool = { id: ToolId | 'from'; name: string; tip: string; i: IconName };
  const T: { name: string; keys: Tool[] }[] = [
    { name: 'Place', keys: [
      { id: 'from', name: 'From', tip: 'Take the places from a layout or the 3D window', i: 'gridFrom' },
      { id: 'byId', name: 'By ID', tip: 'One line by fixture ID', i: 'gridById' },
      { id: 'rows', name: 'By row', tip: 'One line, reading left to right, then down', i: 'gridByRow' },
      { id: 'cols', name: 'By col', tip: 'One line, reading down, then left to right', i: 'gridByCol' },
    ] },
    { name: 'Clean up', keys: [
      { id: 'gaps', name: 'Gaps', tip: 'Close empty columns, rows and layers', i: 'gridGaps' },
      { id: 'offset', name: 'To 0 / 0', tip: 'Move the block to 0 / 0', i: 'gridOrigin' },
    ] },
    { name: 'Align', keys: [
      { id: 'left', name: 'Left', tip: 'Align every row left', i: 'gridLeft' },
      { id: 'centre', name: 'Center', tip: 'Center every row', i: 'gridCentre' },
      { id: 'right', name: 'Right', tip: 'Align every row right', i: 'gridRight' },
    ] },
    { name: 'Spacing', keys: [
      { id: 'spread', name: 'Double', tip: 'Double the X spacing', i: 'gridDouble' },
      { id: 'squeeze', name: 'Halve', tip: 'Halve the X spacing', i: 'gridHalve' },
      { id: 'symmetrical', name: 'Symm.', tip: 'Make the grid symmetrical', i: 'gridSymm' },
    ] },
    { name: 'Turn and flip', keys: [
      { id: 'swap', name: 'Swap', tip: 'Transpose: rows become columns', i: 'gridSwap' },
      { id: 'ccw', name: 'Turn L', tip: 'Rotate 90° left', i: 'gridTurnL' },
      { id: 'cw', name: 'Turn R', tip: 'Rotate 90° right', i: 'gridTurnR' },
      { id: 'mirrorX', name: 'Flip X', tip: 'Mirror left to right', i: 'gridFlipX' },
      { id: 'mirrorY', name: 'Flip Y', tip: 'Mirror top to bottom', i: 'gridFlipY' },
    ] },
  ];
  // Blocks stay whole: 17 keys = one row, 9 = two rows (4 2 3 / 3 5), 6 = three (4 2 / 3 3 / 5).
  const gaps = $derived(cols === 17 ? 4 : cols === 9 ? 2 : 1);
  const run = (t: Tool, e: MouseEvent) => (t.id === 'from' ? onfrom?.((e.currentTarget as HTMLElement).getBoundingClientRect()) : onrun(t.id));
</script>

<div class="tb" style="--key:calc((100% - {gaps} * var(--gap)) / {cols})">
  {#each T as g (g.name)}
    {@const keys = g.keys.filter((t) => onfrom || t.id !== 'from')}
    <div class="g" role="group" aria-label={g.name} style="--n:{keys.length}">
      {#each keys as t (t.id)}
        <button type="button" class="tile c k" title={t.tip} aria-label={t.tip} disabled={!any || (t.id !== 'from' && idle.has(t.id))} onclick={(e) => run(t, e)}>
          <Icon n={t.i} size={23} /><span>{t.name}{#if t.id === 'from'}&nbsp;<Icon n="down" size={11} />{/if}</span></button>
      {/each}
    </div>
  {/each}
</div>

<style>
  .tb { --gap: 10px; flex: 1; margin-right: 8px; min-width: 0; display: flex; flex-wrap: wrap; gap: 4px var(--gap); }
  /* One block per kind: its keys touch and share their borders. */
  .g { flex: none; display: flex; width: calc(var(--key) * var(--n) - 0.02px); }
  .k { flex: 1 1 0; min-width: 0; height: 42px; padding: 0; border-radius: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 1px; }
  .k + .k { margin-left: -1px; }
  .k:first-child { border-radius: 3px 0 0 3px; } .k:last-child { border-radius: 0 3px 3px 0; }
  /* Greyed out, yellow part included; the borders stay, so the block keeps its shape. */
  .k:disabled > :global(*) { opacity: 0.28; filter: grayscale(1); }
  .k span { font-size: 10.5px; line-height: 12px; white-space: nowrap; }
</style>
