<script lang="ts">
  // MA3 Phaser Editor 1D view: one grid per attribute (and layer), stacked, bold lines
  // on the beats, a check box per attribute (the editor's At Filter: a
  // greyed attribute is left alone). Drag a step up / down to change its
  // value; the other ticked attributes of that step move by the same
  // amount (MA3: enabled attributes are modified together). Drag sideways
  // (past 10 px) to move the step in time.
  import { startDrag } from '../lib/drag';
  import { phaserEdit as pe } from '../lib/phaserEdit.svelte';
  import { cycleBeats, layerValue, motionEnd, setStarts, stepStarts, timeline } from '../lib/phaser';
  import { SHORT, groupOf } from '../lib/attributes';
  import type { Phaser } from '../lib/types';

  let { small = false }: { small?: boolean } = $props();
  const p = $derived(pe.phaser);
  let W = $state(0), H = $state(0);
  const attrs = $derived(pe.attrs);
  const HEAD = 18;
  // An attribute with an absolute and a relative layer gets a row for each (like the Sheet).
  const layers = $derived(attrs.flatMap((a) => (pe.hasBoth([a]) ? [[a, false], [a, true]] : [[a, pe.relOf(a)]]) as [string, boolean][]));
  // Rows share the height; each at least 56 px (more rows scroll).
  const rowH = $derived(Math.max(56, Math.floor((H - 2) / Math.max(1, layers.length))));
  const PADX = 12, PADY = 7;
  const plotH = $derived(rowH - HEAD - 2);
  const X = (x: number) => PADX + x * Math.max(1, W - 2 * PADX);
  const beats = $derived(p ? cycleBeats(p) : 1);
  const beatLines = $derived(Array.from({ length: Math.max(0, Math.min(64, Math.round(beats * 4)) - 1) }, (_, k) => ({ x: (k + 1) / (beats * 4), bold: (k + 1) % 4 === 0 })));

  type Row = { key: string; a: string; rel: boolean; at: number[]; vals: number[]; lo: number; hi: number; path: string; out?: string };
  const rows = $derived.by<Row[]>(() => {
    if (!p || !W) return [];
    const flat = { ...p, size: 1 } as Phaser;
    return layers.map(([a, rel]) => {
      const vals = pe.valuesIn(a, rel);
      let lo = 0, hi = 1;
      if (rel) {
        const far = [...vals.map(Math.abs)];
        for (let k = 0; k < 48; k++) far.push(Math.abs(layerValue(flat, a, k / 48, true) ?? 0));
        const m = Math.max(0.25, Math.ceil(Math.min(1, Math.max(...far)) * 1.25 * 20) / 20);
        lo = -m; hi = m;
      }
      const N = Math.max(80, Math.min(320, Math.round(W / 2)));
      let d = '', out = '';
      // MA3: the absolute grid also shows the output, the relative layer
      // added on top (Rel -50 % pulls the curve down).
      const both = !rel && pe.hasBoth([a]);
      for (let k = 0; k <= N; k++) {
        const v = layerValue(flat, a, k / N, rel) ?? (rel ? 0 : pe.baseAbs(a));
        d += `${k ? 'L' : 'M'}${X(k / N).toFixed(1)} ${yIn(v, lo, hi).toFixed(1)}`;
        if (both) out += `${k ? 'L' : 'M'}${X(k / N).toFixed(1)} ${yIn(Math.max(0, Math.min(1, v + (layerValue(flat, a, k / N, true) ?? 0))), lo, hi).toFixed(1)}`;
      }
      return { key: `${a}:${rel}`, a, rel, at: timeline(p, a)[0], vals, lo, hi, path: d, out: both ? out : undefined };
    });
  });
  function yIn(v: number, lo: number, hi: number) { return HEAD + PADY + (1 - (v - lo) / (hi - lo)) * Math.max(1, plotH - 2 * PADY); }

  // ---- dragging
  let drag: { row: Row; i: number; x0: number; y0: number; v0: number; timed: boolean; others: Row[]; el: Element } | null = null;
  function grab(e: PointerEvent, row: Row, i: number) {
    e.stopPropagation();
    if (drag || e.button !== 0) return;
    pe.step = i;
    // The other ticked attributes move with it, in the same layer.
    // MA3: a drag moves the ticked attributes of the same feature (Pan
    // with Tilt); another feature (Dimmer) never comes along, ticked or not.
    const fg = groupOf(row.a).name;
    const others = pe.on(row.a) ? rows.filter((r) => r.a !== row.a && r.rel === row.rel && pe.on(r.a) && groupOf(r.a).name === fg).map((r) => ({ ...r, vals: r.vals.slice() })) : [];
    const el = e.currentTarget as Element;
    drag = { row, i, x0: e.clientX, y0: e.clientY, v0: row.vals[i], timed: false, others, el };
    startDrag(el, e, { move, end: () => { drag = null; pe.flush(); } });
  }
  function move(e: PointerEvent) {
    if (!drag || !p) return;
    const { row, i } = drag;
    if (Math.abs(e.clientX - drag.x0) > 10) drag.timed = true;
    const dv = (-(e.clientY - drag.y0) / Math.max(1, plotH - 2 * PADY)) * (row.hi - row.lo);
    const v = Math.round((drag.v0 + dv) * 100) / 100;
    const host = (drag.el.closest('.curves') as HTMLElement).getBoundingClientRect();
    const x = (e.clientX - host.left - PADX) / Math.max(1, W - 2 * PADX);
    const timed = drag.timed, others = drag.others;
    pe.update((q) => {
      pe.putAt(q, i, row.a, row.rel, v);
      for (const o of others) pe.putAt(q, i, o.a, o.rel, Math.round((o.vals[i] + (v - drag!.v0)) * 100) / 100);
      if (timed && i > 0) {
        // MA3: unticked attributes and other features keep their timing (Width
        // per attribute). Nothing else in the phaser: the step moves for all.
        const moving = [row.a, ...pe.attrs.filter((a) => a !== row.a && pe.on(a) && pe.on(row.a) && groupOf(a).name === groupOf(row.a).name)];
        const alone = pe.attrs.some((a) => !moving.includes(a));
        const st = stepStarts(q, row.a);
        st[i] = Math.max(st[i - 1] + 0.01, Math.min((st[i + 1] ?? motionEnd(q)) - 0.01, Math.round(x * 200) / 200));
        setStarts(q, st, alone ? [...new Set(moving)] : undefined);
      }
    });
  }
  const fmt = (r: Row, v: number) => `${r.rel && v > 0 ? '+' : ''}${Math.round(v * 100)}`;
</script>

<div class="curves" bind:clientWidth={W} bind:clientHeight={H} role="group" aria-label="1D view, one grid per attribute">
  {#each rows as r (r.key)}
    {@const on = pe.on(r.a)}
    <div class="row" class:off={!on} style="height:{rowH}px">
      <svg width={W} height={rowH - 2} role="img" aria-label="{r.a} {r.rel ? 'relative' : 'absolute'} curve">
        <rect x={PADX} y={HEAD + PADY} width={Math.max(0, W - 2 * PADX)} height={Math.max(0, plotH - 2 * PADY)} class="well" />
        {#each beatLines as b}<line x1={X(b.x)} x2={X(b.x)} y1={HEAD + PADY} y2={plotH - PADY + HEAD} class:bold={b.bold} class="beat" />{/each}
        {#if r.rel}<line x1={PADX} x2={W - PADX} y1={yIn(0, r.lo, r.hi)} y2={yIn(0, r.lo, r.hi)} class="zero" />{/if}
        <path d={r.path} class="line" class:under={!!r.out} />
        {#if r.out}<path d={r.out} class="out" />{/if}
        {#each r.at as s, i}
          <circle cx={X(s)} cy={yIn(r.vals[i], r.lo, r.hi)} r="14" class="hit" role="slider" tabindex="-1" aria-label="{r.a} {r.rel ? 'Rel' : 'Abs'} step {i + 1}"
            aria-valuenow={Math.round(r.vals[i] * 100)} onpointerdown={(e) => grab(e, r, i)} />
          <rect x={X(s) - 4} y={yIn(r.vals[i], r.lo, r.hi) - 4} width="8" height="8" class="sq" class:rel={r.rel} class:on={pe.picked(i)} pointer-events="none" />
          {#if !small && pe.picked(i) && pe.selStep !== null}<text x={X(s) + 8} y={yIn(r.vals[i], r.lo, r.hi) - 6} class="t">{fmt(r, r.vals[i])}</text>{/if}
        {/each}
      </svg>
      <button type="button" class="head" onclick={() => pe.toggleOn(r.a)} title="Tick: edits change {r.a}. Grey: {r.a} is left alone">
        <span class="cb" class:on>{on ? '✓' : ''}</span><b>{SHORT[r.a] ?? r.a}</b><span class="dim">{r.rel ? 'Rel' : 'Abs'} · {r.rel ? `±${Math.round(r.hi * 100)} %` : '0 … 100 %'}</span>{#if r.out}<span class="okey"></span><span class="dim">Abs + Rel</span>{/if}
      </button>
    </div>
  {/each}
</div>

<style>
  .curves { flex: 1; min-height: 0; overflow-y: auto; position: relative; }
  .row { position: relative; border-bottom: 1px solid #1f1f1f; }
  .row svg { display: block; touch-action: none; }
  .head { position: absolute; left: 6px; top: 2px; display: flex; gap: 6px; align-items: center; background: none; border: 0; color: #e8e8e8; font-size: 11px; padding: 0 4px; height: 16px; cursor: pointer; }
  .head b { font-weight: 700; }
  .cb { width: 12px; height: 12px; border: 1px solid #6a6a6a; border-radius: 2px; display: inline-flex; align-items: center; justify-content: center; font-size: 10px; line-height: 1; }
  .cb.on { border-color: var(--sel); color: #111; background: var(--sel); }
  .off .head b { color: #7a7a7a; }
  .off .line { stroke: #6a4040; }
  .well { fill: #0d0d0d; stroke: #24345a; }
  .beat { stroke: #18233d; }
  .beat.bold { stroke: #2d4373; stroke-width: 1.5; }
  .zero { stroke: #2c2c2c; stroke-dasharray: 3 3; }
  .line { fill: none; stroke: var(--prog); stroke-width: 2; }
  .line.under { stroke-width: 1.5; stroke-dasharray: 4 3; opacity: .6; }
  .out { fill: none; stroke: #f0f0f0; stroke-width: 2; pointer-events: none; }
  .okey { width: 14px; height: 2px; background: #f0f0f0; margin-left: 6px; }
  .sq { fill: var(--sel); stroke: var(--sel); stroke-width: 1.5; opacity: .55; }
  .sq.rel { fill: #0d0d0d; }
  .sq.on { opacity: 1; }
  .hit { fill: transparent; cursor: grab; outline: none; }
  .t { fill: var(--sel); font: 10px var(--mono, monospace); }
  .dim { color: #8f8f8f; }
</style>
