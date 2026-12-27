<script lang="ts">
  // MA3 Selection Grid Tool Bar. Each icon draws what the boxes will do; one row in large windows.
  import type { ToolId } from '../lib/gridTools';

  let { size = 'large', disabled = false, onrun, onfrom }: {
    size?: 'large' | 'medium' | 'small'; disabled?: boolean; onrun: (t: ToolId) => void; onfrom: (at: DOMRect) => void;
  } = $props();
  // Boxes [x, y, w?, h?] on a 28 x 24 field; `p` = arrow and axis strokes, `dim` = where boxes were.
  interface Icon { b?: number[][]; dim?: number[][]; p?: string; axis?: string; t?: string }
  const row = (y: number, x: number, n: number) => Array.from({ length: n }, (_, i) => [x + i * 7, y]);
  const T: { id: ToolId; name: string; tip: string; i: Icon }[][] = [
    [
      { id: 'byId', name: 'By ID', tip: 'One line by fixture ID', i: { b: row(15, 4, 3), t: '123' } },
      { id: 'rows', name: 'By row', tip: 'One line, reading left to right, then down', i: { p: 'M4 6H23L5 18H22M18.500 14.500L22 18L18.500 21.500' } },
      { id: 'cols', name: 'By col', tip: 'One line, reading down, then left to right', i: { p: 'M6 3V21L20 4V19M16.500 15.500L20 19L23.500 15.500' } },
    ],
    [
      { id: 'gaps', name: 'Gaps', tip: 'Close empty columns, rows and layers', i: { b: [[1, 9], [21, 9]], p: 'M8.500 12H12.500M10.500 9.500L13 12L10.500 14.500M19.500 12H15.500M17.500 9.500L15 12L17.500 14.500' } },
      { id: 'offset', name: 'To 0 / 0', tip: 'Move the block to 0 / 0', i: { b: [[17, 15]], p: 'M3 21V3H25M16 14L8 7M8 11.500V7H12.500' } },
    ],
    [
      { id: 'left', name: 'Left', tip: 'Align every row left', i: { b: [...row(5, 6, 3), ...row(13, 6, 2)], axis: 'M3 2V22' } },
      { id: 'centre', name: 'Center', tip: 'Center every row', i: { b: [...row(5, 4, 3), ...row(13, 7.5, 2)], axis: 'M14 1V4M14 20V23' } },
      { id: 'right', name: 'Right', tip: 'Align every row right', i: { b: [...row(5, 2, 3), ...row(13, 9, 2)], axis: 'M25 2V22' } },
    ],
    [
      { id: 'swap', name: 'Swap', tip: 'Transpose: rows become columns', i: { b: [[3, 2], [3, 9], [3, 16]], dim: [[10, 2], [17, 2]], p: 'M21 11C21 16 18 18 13 18M15.500 15L12.500 18L15.500 21' } },
      { id: 'ccw', name: 'Turn L', tip: 'Rotate 90° left', i: { b: [[11, 11]], p: 'M6 16A9 9 0 1 1 22 16M2.500 12.500L6 16.500L9.500 12.500' } },
      { id: 'cw', name: 'Turn R', tip: 'Rotate 90° right', i: { b: [[11, 11]], p: 'M22 16A9 9 0 1 0 6 16M18.500 12.500L22 16.500L25.500 12.500' } },
      { id: 'mirrorX', name: 'Flip ↔', tip: 'Mirror left to right', i: { b: [[18, 5], [18, 12]], dim: [[4, 5], [4, 12]], axis: 'M14 2V22' } },
      { id: 'mirrorY', name: 'Flip ↕', tip: 'Mirror top to bottom', i: { b: [[7, 15], [14, 15]], dim: [[7, 3], [14, 3]], axis: 'M2 12H26' } },
    ],
    [
      { id: 'spread', name: 'Double', tip: 'Double the X spacing', i: { b: [[7, 9], [15, 9]], p: 'M6 12H1.500M4 9.500L1.500 12L4 14.500M22 12H26.500M24 9.500L26.500 12L24 14.500' } },
      { id: 'squeeze', name: 'Halve', tip: 'Halve the X spacing', i: { b: [[8, 9], [14, 9]], p: 'M1.500 12H6M3.500 9.500L6 12L3.500 14.500M26.500 12H22M24.500 9.500L22 12L24.500 14.500' } },
      { id: 'symmetrical', name: 'Symm.', tip: 'Make the grid symmetrical', i: { b: [...row(3, 7.5, 2), ...row(11, 4, 3)], axis: 'M14 0V24' } },
    ],
  ];
</script>

{#snippet key(name: string, tip: string, i: Icon, run: (e: MouseEvent) => void)}
  <button type="button" class="tile c k" title={tip} aria-label={tip} {disabled} onclick={run}>
    <svg viewBox="0 0 28 24" aria-hidden="true">
      {#if i.axis}<path class="axis" d={i.axis} />{/if}
      {#each i.dim ?? [] as [x, y], n (n)}<rect class="dim" {x} {y} width="6" height="6" />{/each}
      {#each i.b ?? [] as [x, y], n (n)}<rect {x} {y} width="6" height="6" />{/each}
      {#if i.p}<path d={i.p} />{/if}
      {#if i.t}<text x="14" y="11" text-anchor="middle">{i.t}</text>{/if}
    </svg><span>{name}</span></button>
{/snippet}
<div class="tb {size}">
  {@render key('From ▾', 'Take the places from a layout or the 3D window', { b: [[3, 4], [19, 2], [11, 14]], p: 'M2 22H26' }, (e) => onfrom((e.currentTarget as HTMLElement).getBoundingClientRect()))}
  {#each T as g, n (n)}{#each g as t, j (t.id)}<span class="w" class:first={j === 0}>{@render key(t.name, t.tip, t.i, () => onrun(t.id))}</span>{/each}{/each}
</div>

<style>
  .tb { display: flex; gap: 2px; padding: 3px; border-bottom: 1px solid var(--line); background: var(--win); }
  .tb > :global(.k), .w { flex: 1 1 0; min-width: 0; }
  .w { display: flex; } .w > :global(.k) { flex: 1; min-width: 0; }
  .large .first { margin-left: 5px; }
  .k { height: 54px; padding: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 3px; }
  svg { width: 30px; height: 26px; flex: none; }
  rect { fill: var(--sel); } rect.dim { fill: none; stroke: #8a8a8a; stroke-width: 1; }
  path { fill: none; stroke: #e6e6e6; stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }
  .axis { stroke: #d0686d; stroke-width: 1.5; }
  text { font: 700 10px var(--mono, monospace); fill: #e6e6e6; }
  .k span { font-size: 11px; line-height: 13px; white-space: nowrap; }
  .medium, .small { display: grid; grid-template-columns: repeat(9, 1fr); }
  .small { grid-template-columns: repeat(6, 1fr); }
  .small .k { height: 39px; gap: 0; } .small svg { width: 25px; height: 21px; } .small .k span { font-size: 10px; line-height: 12px; }
</style>
