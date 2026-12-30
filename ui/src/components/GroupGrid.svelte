<script lang="ts">
  // What is in the group (Group editor), two views. List: the fixtures in the
  // group's order, drag the grip to move one. Grid: the group's own selection
  // grid with its tools; tap boxes to pick them, drag to move.
  import { untrack } from 'svelte';
  import { idleTools, moveCells, pressTool, type Cell3, type Halved, type ToolId } from '../lib/gridTools';
  import type { FixtureId } from '../lib/types';
  import Icon from './Icon.svelte';
  import SelGridTools from './SelGridTools.svelte';

  let { cells, name, set, order, remove, title }: { /** The fixtures in their new order. */ order: (f: FixtureId[]) => void; /** Left out on narrow screens, where the tab says it. */ title?: string; remove: (f: FixtureId[]) => void; cells: Cell3[]; name: (f: FixtureId) => string; set: (c: Cell3[]) => void } = $props();
  let picked = $state<ReadonlySet<FixtureId>>(new Set());
  // A group stored with its own grid opens on Grid, a plain one (a single row in order) on List.
  let view = $state<'list' | 'grid'>(untrack(() => cells.some((c, i) => c[1] !== i || c[2])) ? 'grid' : 'list');
  const RH = 48;
  let g = $state<{ i: number; y: number; dy: number } | null>(null); // the row on its way
  const to = $derived(g ? Math.min(cells.length - 1, Math.max(0, g.i + Math.round(g.dy / RH))) : -1);
  const shift = (i: number) => (!g ? 0 : i === g.i ? g.dy : i > g.i && i <= to ? -RH : i < g.i && i >= to ? RH : 0);
  function drop() {
    if (!g) return;
    const l = cells.map((c) => c[0]), [f] = l.splice(g.i, 1), at = to, from = g.i;
    g = null;
    l.splice(at, 0, f); if (at !== from) order(l);
  }
  const pick = (f: FixtureId) => { const n = new Set(picked); if (!n.delete(f)) n.add(f); picked = n; };
  let W = $state(600), H = $state(400);
  let halves: Halved[] = [];
  const cols = $derived(Math.max(8, ...cells.map((c) => c[1] + 2)));
  const cw = $derived(Math.max(54, Math.min(84, Math.floor(W / cols)))), ch = $derived(Math.round(Math.min(58, cw * 0.9)));
  const nx = $derived(Math.max(cols, Math.ceil(W / cw))), ny = $derived(Math.max(1 + Math.max(0, ...cells.map((c) => c[2])), Math.ceil(H / ch)));
  const idle = $derived(idleTools(cells, picked));
  function tool(t: ToolId) { const r = pressTool(t, cells, picked, halves); halves = r.halves; set(r.cells); }
  let d = $state<{ f: FixtureId; x: number; y: number; dx: number; dy: number } | null>(null);
  const moving = (f: FixtureId) => !!d && (d.f === f || (picked.has(d.f) && picked.has(f)));
  function up() {
    if (!d) return;
    const { f, dx, dy } = d, on = picked.has(f) ? picked : new Set([f]);
    d = null;
    if (Math.hypot(dx, dy) < 7) return pick(f);
    const here = cells.filter((c) => on.has(c[0]));
    const mx = Math.max(Math.round(dx / cw), -Math.min(...here.map((c) => c[1]))), my = Math.max(Math.round(dy / ch), -Math.min(...here.map((c) => c[2])));
    set(moveCells(cells, on, mx, my));
  }
</script>

<div class="hd"><i>{#if title}<b>{title}</b><span>{cells.length}</span>{/if}</i>
  <button type="button" class:on={view === 'list'} aria-pressed={view === 'list'} onclick={() => (view = 'list')}>List</button><button type="button" class:on={view === 'grid'} aria-pressed={view === 'grid'} onclick={() => (view = 'grid')}>Grid</button>
  <i class="e"><button type="button" disabled={!cells.length} onclick={() => (picked = picked.size === cells.length ? new Set() : new Set(cells.map((c) => c[0])))}>{picked.size && picked.size === cells.length ? 'Pick none' : 'Pick all'}</button><button type="button" class="red" disabled={!picked.size} onclick={() => { remove([...picked]); picked = new Set(); }}>Take out</button></i></div>
{#if view === 'list'}
<div class="ls">
  {#each cells as [f], i (f)}
    <div class="r" class:on={picked.has(f)} class:mv={g?.i === i} style={g ? `transform:translateY(${shift(i)}px)` : ''}>
      <button type="button" class="p" aria-pressed={picked.has(f)} onclick={() => pick(f)}><span class="n">{i + 1}</span><b>{f}</b><span class="l">{name(f)}</span></button>
      <button type="button" class="gr" aria-label="Move {f}" onpointerdown={(e) => { e.currentTarget.setPointerCapture(e.pointerId); g = { i, y: e.clientY, dy: 0 }; }}
        onpointermove={(e) => { if (g) g = { ...g, dy: e.clientY - g.y }; }} onpointerup={drop} onpointercancel={() => (g = null)}><Icon n="menu" /></button>
    </div>
  {/each}
</div>
{:else}
<div class="tools"><SelGridTools cols={W < 480 ? 6 : 9} any={cells.length > 0} {idle} onrun={tool} /></div>
<div class="plan" bind:clientWidth={W} bind:clientHeight={H} style="--w:{cw}px;--h:{ch}px">
  <div class="in" style="width:{nx * cw}px;height:{ny * ch}px">
    {#each cells as [f, x, y] (f)}
      <button type="button" class="b" class:on={picked.has(f)} class:mv={moving(f)} aria-pressed={picked.has(f)} style="left:{x * cw}px;top:{y * ch}px;{moving(f) ? `transform:translate(${d!.dx}px,${d!.dy}px)` : ''}"
        onpointerdown={(e) => { e.currentTarget.setPointerCapture(e.pointerId); d = { f, x: e.clientX, y: e.clientY, dx: 0, dy: 0 }; }}
        onpointermove={(e) => { if (d) d = { ...d, dx: e.clientX - d.x, dy: e.clientY - d.y }; }} onpointerup={up} onpointercancel={() => (d = null)}><b>{f}</b>{#if cw > 58}<span>{name(f)}</span>{/if}</button>
    {/each}
  </div>
</div>
{/if}

<style>
  .tools { flex: none; display: flex; padding: 6px 0 6px 6px; background: #161616; }
  .hd { flex: none; display: flex; align-items: center; gap: 2px; height: 51px; background: #1e1e1e; border-top: 3px solid #2b5278; font-size: 15px; color: #fff; } .hd b { padding: 0 10px 0 14px; } .hd span { color: var(--sel); font-weight: 700; } .hd i { flex: 1 1 0; display: flex; align-items: center; align-self: stretch; font-style: normal; white-space: nowrap; } .hd .e { justify-content: flex-end; gap: 2px; }
  .hd button { align-self: stretch; min-width: 76px; padding: 0 10px; border: 0; border-radius: 0; background: #2a2a2a; color: var(--bright); font: inherit; font-size: 13px; font-weight: 600; } .hd .on { background: var(--sel-bg); color: var(--sel); box-shadow: inset 0 0 0 1px var(--sel-line); } .hd .red { color: #f0a49a; } .hd button:disabled { color: #6a6a6a; }
  .ls { flex: 1; min-height: 0; overflow-y: auto; }
  .r { height: 48px; display: flex; border-bottom: 1px solid #0b0b0b; background: #232323; color: var(--bright); }
  .r button { border: 0; border-radius: 0; background: none; color: inherit; font: inherit; }
  .p { flex: 1; min-width: 0; display: grid; grid-template-columns: 34px 62px 1fr; align-items: center; padding: 0 0 0 14px; font-size: 14px; text-align: left; }
  .n { font: 12px var(--mono); color: #8a8a8a; } .p b { font-size: 16px; } .l { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .gr { width: 56px; flex: none; font-size: 18px; color: #8a8a8a !important; touch-action: none; cursor: grab; }
  .r.on { background: var(--sel-bg); color: var(--sel); box-shadow: inset 3px 0 0 var(--sel); }
  .r.mv { position: relative; z-index: 2; background: #3a3a3a; box-shadow: 0 6px 18px #000; }
  .plan { flex: 1; min-height: 0; overflow: auto; background: #0b0b0b; }
  .in { position: relative; background: linear-gradient(90deg, #262626 1px, transparent 1px) 0 0 / var(--w) var(--h), linear-gradient(#262626 1px, transparent 1px) 0 0 / var(--w) var(--h); }
  .b { overflow: hidden; position: absolute; width: calc(var(--w) - 2px); height: calc(var(--h) - 2px); margin: 1px 0 0 1px; border: 0; border-radius: 0; background: #363636; color: var(--bright); font: inherit; text-align: left; padding: 5px 6px;
    display: flex; flex-direction: column; justify-content: space-between; touch-action: none; }
  .b b { font-size: 15px; line-height: 1; } .b span { font-size: 11px; color: #bdbdbd; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .b.on { background: var(--sel-bg); color: var(--sel); box-shadow: inset 0 0 0 2px var(--sel); } .b.on span { color: var(--sel); }
  .b.mv { z-index: 2; opacity: .85; }
</style>
