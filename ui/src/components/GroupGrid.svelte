<script lang="ts">
  // What is in the group (Group editor), two views. List: the fixtures in the
  // group's order, drag the grip to move one; an arrow unfolds a fixture's cells. Grid: the group's own selection
  // grid with its tools; tap boxes to pick them, drag to move.
  import { untrack } from 'svelte';
  import { idleTools, moveCells, pressTool, type Cell3, type Halved, type ToolId } from '../lib/gridTools';
  import { isCell, mainOf } from '../lib/fixtureId';
  import { isOpen, toggle as flip, type Open } from '../lib/fold';
  import type { FixtureId } from '../lib/types';
  import Icon from './Icon.svelte';
  import SelGridTools from './SelGridTools.svelte';

  let { cells, name, set, order, remove, title, cellsOf }: { /** A whole fixture's cells. */ cellsOf: (f: FixtureId) => FixtureId[]; /** The fixtures in their new order. */ order: (f: FixtureId[]) => void; /** Left out on narrow screens, where the tab says it. */ title?: string; remove: (f: FixtureId[]) => void; cells: Cell3[]; name: (f: FixtureId) => string; set: (c: Cell3[]) => void } = $props();
  let picked = $state<ReadonlySet<FixtureId>>(new Set());
  // A group stored with its own grid opens on Grid, a plain one (a single row in order) on List.
  let view = $state<'list' | 'grid'>(untrack(() => cells.some((c, i) => c[1] !== i || c[2])) ? 'grid' : 'list');
  const RH = 48;
  let g = $state<{ i: number; y: number; dy: number } | null>(null); // the row on its way
  // An unfolded fixture's cells hang under its row and travel with it.
  let open = $state<Open>(new Set());
  const kidsOf = (f: FixtureId) => (isCell(f) || !isOpen(open, mainOf(f)) ? [] : cellsOf(f));
  const heights = $derived(cells.map(([f]) => RH * (1 + kidsOf(f).length)));
  const to = $derived.by(() => {
    if (!g) return -1;
    let at = g.i, left = Math.abs(g.dy);
    const step = g.dy > 0 ? 1 : -1;
    while (at + step >= 0 && at + step < cells.length && left > heights[at + step] / 2) { at += step; left -= heights[at]; }
    return at;
  });
  const shift = (i: number) => (!g ? 0 : i === g.i ? g.dy : i > g.i && i <= to ? -heights[g.i] : i < g.i && i >= to ? heights[g.i] : 0);
  function drop() {
    if (!g) return;
    const l = cells.map((c) => c[0]), [f] = l.splice(g.i, 1), at = to, from = g.i;
    g = null;
    l.splice(at, 0, f); if (at !== from) order(l);
  }
  // Only what is still in the group (another screen can change it): members, or cells of a whole fixture.
  const inside = $derived(new Set(cells.map((c) => c[0])));
  const allPicked = $derived(cells.length > 0 && cells.every((c) => picked.has(c[0])));
  /** A fixture and its cells are never picked together. */
  const pick = (f: FixtureId) => { const n = new Set(picked); if (!n.delete(f)) { for (const k of [...n]) if (isCell(k) !== isCell(f) && mainOf(k) === mainOf(f)) n.delete(k); n.add(f); } picked = n; };
  /** The grid has one box per member, so cells of a whole fixture don't count there. */
  const show = (v: 'list' | 'grid') => { view = v; if (v === 'grid') picked = new Set([...picked].filter((f) => inside.has(f))); };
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
  <button type="button" class:on={view === 'list'} aria-pressed={view === 'list'} onclick={() => show('list')}>List</button><button type="button" class:on={view === 'grid'} aria-pressed={view === 'grid'} onclick={() => show('grid')}>Grid</button>
  <i class="e"><button type="button" disabled={!cells.length} onclick={() => (picked = allPicked ? new Set() : new Set(cells.map((c) => c[0])))}>{allPicked ? 'Pick none' : 'Pick all'}</button><button type="button" class="red" disabled={!picked.size} onclick={() => { remove([...picked]); picked = new Set(); }}>Take out</button></i></div>
{#if view === 'list'}
<div class="ls">
  {#each cells as [f], i (f)}
    {@const n = isCell(f) ? 0 : cellsOf(f).length}
    <div class="unit" class:mv={g?.i === i} style={g ? `transform:translateY(${shift(i)}px)` : ''}>
    <div class="r" class:on={picked.has(f)}>
      <button type="button" class="p" aria-pressed={picked.has(f)} onclick={() => pick(f)}><span class="n">{i + 1}</span><b>{f}</b><span class="l">{name(f)}{#if n}<span class="kids">{n}</span>{/if}</span></button>
      {#if n}<button type="button" class="fold" class:open={isOpen(open, mainOf(f))} aria-expanded={isOpen(open, mainOf(f))} aria-label="{isOpen(open, mainOf(f)) ? 'Fold' : 'Unfold'} {n} cells of {name(f)}" onclick={() => (open = flip(open, mainOf(f), []))}></button>{/if}
      <button type="button" class="gr" aria-label="Move {f}" onpointerdown={(e) => { e.currentTarget.setPointerCapture(e.pointerId); g = { i, y: e.clientY, dy: 0 }; }}
        onpointermove={(e) => { if (g) g = { ...g, dy: e.clientY - g.y }; }} onpointerup={drop} onpointercancel={() => (g = null)}><Icon n="menu" /></button>
    </div>
    {#each kidsOf(f) as k (k)}<div class="r kid" class:on={picked.has(k) || picked.has(f)}><button type="button" class="p" aria-pressed={picked.has(k) || picked.has(f)} onclick={() => pick(k)}><span></span><b>{k}</b><span class="l">{name(k)}</span></button></div>{/each}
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
  .r { position: relative; height: 48px; display: flex; border-bottom: 1px solid #0b0b0b; background: #232323; color: var(--bright); }
  .r button { border: 0; border-radius: 0; background: none; color: inherit; font: inherit; }
  .p { flex: 1; min-width: 0; display: grid; grid-template-columns: 34px 86px 1fr; align-items: center; padding: 0 0 0 14px; font-size: 14px; text-align: left; }
  .n { font: 12px var(--mono); color: #8a8a8a; } .p b { font-size: 16px; } .l { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .gr { width: 56px; flex: none; font-size: 18px; color: #8a8a8a !important; touch-action: none; cursor: grab; }
  .r.on { background: var(--sel-bg); color: var(--sel); box-shadow: inset 3px 0 0 var(--sel); }
  .unit.mv { position: relative; z-index: 2; box-shadow: 0 6px 18px #000; } .unit.mv .r { background: #3a3a3a; }
  .r .fold { position: absolute; left: 90px; top: 0; width: 44px; height: 47px; padding: 0; color: #a8a8a8; cursor: pointer; }
  .fold::before { content: ''; position: absolute; left: 50%; top: 50%; margin: -6px 0 0 -4px; border-left: 8px solid currentColor; border-top: 6px solid transparent; border-bottom: 6px solid transparent; transition: transform .12s; }
  .fold.open::before { transform: rotate(90deg); }
  .kids { margin-left: 8px; font-size: 12px; color: #8a8a8a; }
  .kid:not(.on) { background: #1a1a1a; } .kid .p b { font-size: 14px; font-weight: 600; }
  .plan { flex: 1; min-height: 0; overflow: auto; background: #0b0b0b; }
  .in { position: relative; background: linear-gradient(90deg, #262626 1px, transparent 1px) 0 0 / var(--w) var(--h), linear-gradient(#262626 1px, transparent 1px) 0 0 / var(--w) var(--h); }
  .b { overflow: hidden; position: absolute; width: calc(var(--w) - 2px); height: calc(var(--h) - 2px); margin: 1px 0 0 1px; border: 0; border-radius: 0; background: #363636; color: var(--bright); font: inherit; text-align: left; padding: 5px 6px;
    display: flex; flex-direction: column; justify-content: space-between; touch-action: none; }
  .b b { font-size: 15px; line-height: 1; } .b span { font-size: 11px; color: #bdbdbd; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .b.on { background: var(--sel-bg); color: var(--sel); box-shadow: inset 0 0 0 2px var(--sel); } .b.on span { color: var(--sel); }
  .b.mv { z-index: 2; opacity: .85; }
</style>
