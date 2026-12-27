<script lang="ts">
  // Setup panel of the Selection grid: everything that rearranges boxes, in words.
  // Beside the grid in large windows (all rows), three short pages in smaller ones.
  import type { ToolId } from '../lib/gridTools';

  let { paged = false, below = false, over = false, count, picked, cols, cellType, moved, canShow, ontool, onshift, onwrap, onfrom, onall, onkeep, onhide }: {
    paged?: boolean; below?: boolean; over?: boolean; count: number; picked: number; cols: number; cellType: string | null;
    /** MAtricks draw the boxes elsewhere: only Keep / Hide make sense. */
    moved: boolean; canShow: boolean;
    ontool: (t: ToolId) => void; onshift: (dx: number, dy: number, dz: number) => void; onwrap: (n: number) => void;
    onfrom: (at: DOMRect) => void; onall: () => void; onkeep: () => void; onhide: () => void;
  } = $props();
  type Row = { name: string; tools: [ToolId, string, string][] };
  const LINE: Row[] = [
    { name: 'One line', tools: [['byId', 'By ID', 'One line by fixture ID'], ['rows', 'By row', 'One line, reading left to right, then down'], ['cols', 'By column', 'One line, reading down, then left to right']] },
    { name: 'Align', tools: [['left', 'Left', 'Align every row left'], ['centre', 'Center', 'Center every row'], ['right', 'Right', 'Align every row right']] },
    { name: 'Remove', tools: [['gaps', 'Gaps', 'Close empty columns, rows and layers'], ['offset', 'Offset', 'Move the block to 0 / 0']] },
  ];
  const TURN: Row[] = [
    { name: 'Turn', tools: [['ccw', '90° left', 'Rotate 90° left'], ['cw', '90° right', 'Rotate 90° right'], ['swap', 'Swap X / Y', 'Rows become columns']] },
    { name: 'Mirror', tools: [['mirrorX', 'Left / right', 'Mirror left to right'], ['mirrorY', 'Top / bottom', 'Mirror top to bottom']] },
    { name: 'Spacing', tools: [['spread', 'Double', 'Double the X spacing'], ['squeeze', 'Halve', 'Halve the X spacing'], ['symmetrical', 'Symmetric', 'Make the grid symmetrical']] },
  ];
  const PAGES = [['move', 'Move'], ['line', 'Line up'], ['turn', 'Turn']] as const;
  let page = $state<'move' | 'line' | 'turn'>('move');
  const rows = $derived(!paged ? [...LINE, ...TURN] : page === 'line' ? LINE : page === 'turn' ? TURN : []);
</script>

<div class="p" class:over class:below>
  {#if moved}
    <p>MAtricks are moving the boxes, so they can't be arranged here.</p>
    <button type="button" class="tile c k" onclick={onkeep}>Keep these places, reset MAtricks</button>
    {#if canShow}<button type="button" class="tile c k" onclick={onhide}>Show the places without MAtricks</button>{/if}
  {:else}
    {#if paged}
      <div class="r">{#each PAGES as [id, name] (id)}<button type="button" class="tile c k" class:sel={page === id} aria-pressed={page === id} onclick={() => (page = id)}>{name}</button>{/each}</div>
    {:else}
      <div class="r hd"><b>{picked ? `${picked} picked` : 'All boxes'}</b><button type="button" class="tile c k fix" onclick={onall}>{picked === count ? 'None' : 'All'}</button></div>
    {/if}
    {#if !paged || page === 'move'}
      <div class="r"><span class="n">Move</span>
        {#each [['X', 1, 0, 0], ['Y', 0, 1, 0], ['Z', 0, 0, 1]] as [n, x, y, z] (n)}
          <span class="s"><button type="button" class="tile c" aria-label="{n} minus 1" disabled={!picked} onclick={() => onshift(-x, -y, -z)}>−</button><i class={n as string}>{n}</i><button type="button" class="tile c" aria-label="{n} plus 1" disabled={!picked} onclick={() => onshift(+x, +y, +z)}>+</button></span>
        {/each}
      </div>
      <div class="r"><span class="n">Columns</span><button type="button" class="tile c k" aria-label="Fewer columns" disabled={cols <= 1} onclick={() => onwrap(cols - 1)}>−</button><span class="v m">{cols}</span><button type="button" class="tile c k" aria-label="More columns" disabled={cols >= count} onclick={() => onwrap(cols + 1)}>+</button></div>
      <div class="r"><span class="n">Places</span><button type="button" class="tile c k" onclick={(e) => onfrom(e.currentTarget.getBoundingClientRect())}>From a layout or 3D ▾</button></div>
    {/if}
    {#each rows as g (g.name)}
      <div class="r" class:gap={!paged && (g === LINE[0] || g === TURN[0])}><span class="n">{g.name}</span>{#each g.tools as [id, label, tip] (id)}<button type="button" class="tile c k" title={tip} onclick={() => ontool(id)}>{label}</button>{/each}</div>
    {/each}
    {#if cellType && (!paged || page === 'move') && !over}<div class="r"><button type="button" class="tile c k" title="MA3 GridStore: Down uses this arrangement for every fixture of this type">Save for all {cellType}</button></div>{/if}
  {/if}
</div>

<style>
  .p { flex: none; width: 310px; display: flex; flex-direction: column; gap: 3px; padding: 4px; border-left: 1px solid var(--line); background: var(--win); overflow: hidden; }
  .p.over { position: absolute; z-index: 5; inset: 0; width: auto; border: 0; }
  p { margin: 4px 4px 6px; font-size: 13px; line-height: 1.35; }
  p ~ .k { flex: 0 1 44px; }
  .r { flex: 1 1 0; min-height: 0; max-height: 44px; display: flex; gap: 3px; align-items: stretch; }
  .p.below { width: auto; border-left: 0; border-top: 1px solid var(--line); height: 158px; }
  .gap { margin-top: 7px; }
  .hd { align-items: center; } .hd b { flex: 1; padding: 0 4px; font-size: 13px; color: #e8a46a; } .hd .fix { flex: none; width: 60px; align-self: stretch; }
  .n { flex: none; width: 56px; align-self: center; padding-left: 4px; font-size: 12px; color: var(--dim); }
  .k { flex: 1 1 0; min-width: 0; height: auto; padding: 0 2px; font-size: 13px; }
  .v { flex: 1; align-self: center; text-align: center; color: var(--bright); }
  .s { flex: 1 1 0; display: flex; align-items: stretch; } .s button { flex: 1; min-width: 0; height: auto; padding: 0; font-size: 16px; }
  i { width: 15px; align-self: center; text-align: center; font: 700 12px var(--mono, monospace); } .X { color: #d0686d; } .Y { color: #6f9be8; } .Z { color: #6fb98a; }
</style>
