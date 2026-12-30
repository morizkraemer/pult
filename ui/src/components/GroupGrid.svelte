<script lang="ts">
  // The group's own selection grid in the Group editor: tap boxes to pick
  // them, drag to move, tools change the picked boxes or all.
  import { idleTools, moveCells, pressTool, type Cell3, type Halved, type ToolId } from '../lib/gridTools';
  import type { FixtureId } from '../lib/types';
  import SelGridTools from './SelGridTools.svelte';

  let { cells, name, set, remove, title }: { /** Left out on narrow screens, where the tab says it. */ title?: string; remove: (f: FixtureId[]) => void; cells: Cell3[]; name: (f: FixtureId) => string; set: (c: Cell3[]) => void } = $props();
  let picked = $state<ReadonlySet<FixtureId>>(new Set());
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
    if (Math.hypot(dx, dy) < 7) { const n = new Set(picked); if (!n.delete(f)) n.add(f); picked = n; return; }
    const here = cells.filter((c) => on.has(c[0]));
    const mx = Math.max(Math.round(dx / cw), -Math.min(...here.map((c) => c[1]))), my = Math.max(Math.round(dy / ch), -Math.min(...here.map((c) => c[2])));
    set(moveCells(cells, on, mx, my));
  }
</script>

<div class="hd">{#if title}<b>{title}</b><span>{cells.length}</span>{/if}<i></i><button type="button" disabled={!cells.length} onclick={() => (picked = picked.size === cells.length ? new Set() : new Set(cells.map((c) => c[0])))}>{picked.size && picked.size === cells.length ? 'Pick none' : 'Pick all'}</button>
  <button type="button" class="red" disabled={!picked.size} onclick={() => { remove([...picked]); picked = new Set(); }}>Take out{picked.size ? ` ${picked.size}` : ''}</button></div>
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

<style>
  .tools { flex: none; display: flex; padding: 6px 0 6px 6px; background: #161616; }
  .hd { flex: none; display: flex; align-items: center; gap: 2px; height: 40px; background: #1e1e1e; border-top: 3px solid #2b5278; font-size: 15px; color: #fff; } .hd b { padding: 0 10px 0 14px; } .hd span { color: var(--sel); font-weight: 700; } .hd i { flex: 1; }
  .hd button { align-self: stretch; min-width: 92px; border: 0; border-radius: 0; background: #2a2a2a; color: var(--bright); font: inherit; font-size: 13px; font-weight: 600; } .hd .red { color: #f0a49a; } .hd button:disabled { color: #6a6a6a; }
  .plan { flex: 1; min-height: 0; overflow: auto; background: #0b0b0b; }
  .in { position: relative; background: linear-gradient(90deg, #262626 1px, transparent 1px) 0 0 / var(--w) var(--h), linear-gradient(#262626 1px, transparent 1px) 0 0 / var(--w) var(--h); }
  .b { overflow: hidden; position: absolute; width: calc(var(--w) - 2px); height: calc(var(--h) - 2px); margin: 1px 0 0 1px; border: 0; border-radius: 0; background: #363636; color: var(--bright); font: inherit; text-align: left; padding: 5px 6px;
    display: flex; flex-direction: column; justify-content: space-between; touch-action: none; }
  .b b { font-size: 15px; line-height: 1; } .b span { font-size: 11px; color: #bdbdbd; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .b.on { background: var(--sel-bg); color: var(--sel); box-shadow: inset 0 0 0 2px var(--sel); } .b.on span { color: var(--sel); }
  .b.mv { z-index: 2; opacity: .85; }
</style>
