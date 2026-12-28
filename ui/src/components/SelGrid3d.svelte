<script lang="ts">
  // The Selection grid seen from the side: columns (X), rows (Y) and layers (Z).
  // Drag turns, pinch or wheel zooms, a tap on a box works as in the flat grid. Boxes always face you, so the IDs stay readable.
  import type { Cell3 } from '../lib/gridTools';
  import type { Fill } from '../lib/cellFill';
  import type { FixtureId } from '../lib/types';
  let { cells, cursor, area, picked, off, fill, ontap }: { cells: Cell3[]; cursor: [number, number, number]; /** Columns and rows the cursor spans. */ area: [number, number]; picked: ReadonlySet<FixtureId>; off: ReadonlySet<FixtureId>; /** Light of these fixtures. */ fill: (ids: FixtureId[]) => Fill; ontap: (f: FixtureId) => void } = $props();
  let W = $state(0), H = $state(0);
  let yaw = $state(-0.5), pitch = $state(0.5), zoom = $state(1);
  const C = 64, LZ = 92;
  const all = $derived([...cells.map((c) => [c[1], c[2], c[3]]), [...cursor], [cursor[0] + area[0] - 1, cursor[1] + area[1] - 1, cursor[2]], [0, 0, 0], ...(cells.length ? [] : [[5, 2, 0]])]);
  const lo = $derived([0, 1, 2].map((k) => Math.min(...all.map((a) => a[k]))));
  const hi = $derived([0, 1, 2].map((k) => Math.max(...all.map((a) => a[k])) + (k < 2 ? 1 : 0)));
  /** Cell corner / centre to plan px and depth. */
  function raw(x: number, y: number, z: number) {
    const X = (x - (lo[0] + hi[0]) / 2) * C, Y = (y - (lo[1] + hi[1]) / 2) * C, Z = (z - (lo[2] + hi[2]) / 2) * LZ;
    const a = X * Math.cos(yaw) - Y * Math.sin(yaw), b = X * Math.sin(yaw) + Y * Math.cos(yaw);
    return { x: a, y: b * Math.sin(pitch) - Z * Math.cos(pitch), d: b * Math.cos(pitch) + Z * Math.sin(pitch) };
  }
  const corners = $derived([lo[0], hi[0]].flatMap((x) => [lo[1], hi[1]].flatMap((y) => [lo[2], hi[2]].map((z) => raw(x, y, z)))));
  const box = $derived({ x0: Math.min(...corners.map((c) => c.x)), x1: Math.max(...corners.map((c) => c.x)), y0: Math.min(...corners.map((c) => c.y)), y1: Math.max(...corners.map((c) => c.y)) });
  const s = $derived(zoom * Math.min(1.5, (W - 110) / Math.max(1, box.x1 - box.x0), (H - 90) / Math.max(1, box.y1 - box.y0)));
  const P = (x: number, y: number, z: number) => { const r = raw(x, y, z); return { x: W / 2 + (r.x - (box.x0 + box.x1) / 2) * s, y: H / 2 + (r.y - (box.y0 + box.y1) / 2) * s, d: r.d }; };
  const span = (a: number, b: number) => Array.from({ length: b - a + 1 }, (_, i) => a + i);
  const planes = $derived(span(lo[2], hi[2]).map((z) => ({ z, lines: [...span(lo[0], hi[0]).map((x) => [P(x, lo[1], z), P(x, hi[1], z)]), ...span(lo[1], hi[1]).map((y) => [P(lo[0], y, z), P(hi[0], y, z)])] })));
  const quad = (x: number, y: number, z: number, w = 1, h = 1) => [[0, 0], [w, 0], [w, h], [0, h]].map(([a, b]) => { const p = P(x + a, y + b, z); return `${p.x},${p.y}`; }).join(' ');
  /** One box per cell; fixtures that share it show as the first and how many more. */
  const boxes = $derived.by(() => {
    const by = new Map<string, { c: Cell3; ids: FixtureId[] }>();
    for (const c of cells) { const k = `${c[1]},${c[2]},${c[3]}`, b = by.get(k); if (b) b.ids.push(c[0]); else by.set(k, { c, ids: [c[0]] }); }
    return [...by.values()].map((b) => ({ ...b, p: P(b.c[1] + 0.5, b.c[2] + 0.5, b.c[3]) })).sort((a, b) => a.p.d - b.p.d);
  });
  const bw = $derived(Math.max(22, Math.min(46, 42 * s)));
  // One finger turns, two zoom. The view takes the pointer only once it moves, so a tap still reaches a box.
  const fingers = new Map<number, { x: number; y: number }>();
  let start = { x: 0, y: 0 }, turned = false;
  const zoomBy = (f: number) => { zoom = Math.max(0.3, Math.min(4, zoom * f)); };
  const apart = () => { const [a, b] = [...fingers.values()]; return Math.hypot(a.x - b.x, a.y - b.y); };
  function down(e: PointerEvent) {
    if (!fingers.size) { start = { x: e.clientX, y: e.clientY }; turned = false; }
    fingers.set(e.pointerId, { x: e.clientX, y: e.clientY });
  }
  function move(e: PointerEvent) {
    const last = fingers.get(e.pointerId);
    if (!last || (!turned && fingers.size < 2 && Math.hypot(e.clientX - start.x, e.clientY - start.y) < 6)) return;
    if (!turned) { turned = true; for (const id of fingers.keys()) (e.currentTarget as HTMLElement).setPointerCapture(id); }
    const now = { x: e.clientX, y: e.clientY };
    if (fingers.size === 2) {
      const was = apart();
      fingers.set(e.pointerId, now);
      if (was > 0) zoomBy(apart() / was);
      return;
    }
    fingers.set(e.pointerId, now);
    yaw -= (now.x - last.x) * 0.008;
    pitch = Math.max(0.12, Math.min(Math.PI / 2, pitch + (now.y - last.y) * 0.008));
  }
  const up = (e: PointerEvent) => fingers.delete(e.pointerId);
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="v" bind:clientWidth={W} bind:clientHeight={H} onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up} onpointerleave={up}
  onwheel={(e) => { e.preventDefault(); zoomBy(Math.exp(-e.deltaY * 0.0015)); }}>
  {#if W && H}
    <svg width={W} height={H} aria-hidden="true">
      {#each planes as pl (pl.z)}{#each pl.lines as [a, b], i (i)}<line x1={a.x} y1={a.y} x2={b.x} y2={b.y} class="gl" />{/each}{/each}
      <polygon points={quad(...cursor, ...area)} class="cur" />
      {#each [['X', [hi[0], lo[1], lo[2]], '#d0686d'], ['Y', [lo[0], hi[1], lo[2]], '#6f9be8'], ['Z', [lo[0], lo[1], hi[2]], '#6fb98a']] as [n, to, col] (n)}
        {@const a = P(lo[0], lo[1], lo[2])}{@const b = P(...(to as [number, number, number]))}
        <line x1={a.x} y1={a.y} x2={b.x} y2={b.y} stroke={col as string} stroke-width="2" />
        <text x={b.x + (b.x >= a.x ? 10 : -10)} y={b.y + (n === 'Z' ? -8 : 14)} fill={col as string} text-anchor="middle">{n}</text>
      {/each}
    </svg>
    {#each boxes as { c, ids, p } (c[0])}
      {@const f = fill(ids)}
      <button type="button" class="b m {f.text}" style:background={f.background || null} class:picked={picked.has(c[0])} class:off={off.has(c[0])} style="left:{p.x}px;top:{p.y}px;{ids.length > 1 ? 'min-width' : 'width'}:{bw}px;height:{bw * 0.72}px;font-size:{Math.max(10, bw * 0.3)}px" onclick={() => { if (!turned) ontap(c[0]); }}>{c[0]}{ids.length > 1 ? ` +${ids.length - 1}` : ''}</button>
    {/each}
    <div class="lg dim">Drag turns · pinch zooms</div>
  {/if}
</div>

<style>
  .v { position: relative; flex: 1; min-height: 0; min-width: 0; overflow: hidden; background: #0e0e0e; touch-action: none; user-select: none; }
  svg { position: absolute; inset: 0; }
  .gl { stroke: #333; stroke-width: 1; }
  .cur { fill: rgba(111, 155, 232, 0.2); stroke: #6f9be8; stroke-width: 2; }
  text { font: 700 12px var(--mono, monospace); }
  .b { position: absolute; transform: translate(-50%, -50%); padding: 0 3px; white-space: nowrap; background: #1b1a14; border: 1px solid var(--sel-line); border-radius: 0; color: var(--sel); min-height: 0; min-width: 0; }
  .b.picked { border: 2px solid #d8823a; color: #e8a46a; }
  .b.lit { color: #000; } .b.mid { color: #fff; text-shadow: 0 0 2px #000, 0 0 2px #000, 0 0 3px #000; }
  .b.off { opacity: 0.45; }
  .lg { position: absolute; left: 8px; bottom: 6px; font-size: 11px; pointer-events: none; }
</style>
