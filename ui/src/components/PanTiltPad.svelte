<script lang="ts">
  // 2D phaser pad (board 19A/19B): Pan → and Tilt ↑ of the edited layer.
  // Points are steps: tap selects, drag moves. The selected point shows its
  // Accel / Decel as Bezier handles, one axis per attribute: a step's fade
  // per attribute is a cubic Hermite, which is a Bezier whose inner control
  // points sit at P + (1 + accel) · (next − P) / 3, so the handles show and
  // set exactly what the engine draws. Purple dots: where each fixture is
  // now (its phase). Relative: the middle is the base position (green).
  import { startDrag } from '../lib/drag';
  import { phaserEdit as pe } from '../lib/phaserEdit.svelte';
  import { layerValue, unitPosition } from '../lib/phaser';
  import { expandUnits } from '../lib/fixtureId';
  import { engine } from '../lib/engine.svelte';
  import type { Phaser } from '../lib/types';

  let { size, now, small = false }: { size: number; now: number; small?: boolean } = $props();

  const p = $derived(pe.phaser);
  const rel = $derived(pe.relative);
  const S = $derived(Math.max(60, size));
  // Labels only where there is room for them.
  const labels = $derived(!small && S >= 320);
  const PAD = $derived(small ? 8 : 14);
  const X = (v: number) => PAD + pe.norm(v) * (S - 2 * PAD);
  const Y = (v: number) => PAD + (1 - pe.norm(v)) * (S - 2 * PAD);
  const pan = $derived(pe.valuesOf('Pan'));
  const tilt = $derived(pe.valuesOf('Tilt'));
  const n = $derived(pan.length);
  // An axis the phaser does not move sits at the base (relative) or the middle.
  const none = $derived(rel ? 0 : 0.5);

  const path = $derived.by(() => {
    if (!p) return '';
    const flat = { ...p, size: 1 } as Phaser;
    let d = '';
    const N = 240;
    for (let k = 0; k <= N; k++) {
      const a = layerValue(flat, 'Pan', k / N, rel) ?? none, b = layerValue(flat, 'Tilt', k / N, rel) ?? none;
      d += `${k ? 'L' : 'M'}${X(a).toFixed(1)} ${Y(b).toFixed(1)}`;
    }
    return d + (pe.attrs.includes('Pan') && pe.attrs.includes('Tilt') ? 'Z' : '');
  });

  // Handles of the selected step: out = its Accel (leaving), in = its Decel (arriving).
  const sel = $derived(pe.selStep);
  const handles = $derived.by(() => {
    if (small || sel === null || n < 2) return null;
    const i = sel, nx = (i + 1) % n, pv = (i - 1 + n) % n;
    const out = {
      pan: pan[i] + (1 + pe.easeOf(i, 'Pan', 'accel')) * (pan[nx] - pan[i]) / 3,
      tilt: tilt[i] + (1 + pe.easeOf(i, 'Tilt', 'accel')) * (tilt[nx] - tilt[i]) / 3,
    };
    const inn = {
      pan: pan[i] - (1 + pe.easeOf(i, 'Pan', 'decel')) * (pan[i] - pan[pv]) / 3,
      tilt: tilt[i] - (1 + pe.easeOf(i, 'Tilt', 'decel')) * (tilt[i] - tilt[pv]) / 3,
    };
    return { i, nx, pv, out, inn };
  });

  // Live phase dots: each fixture of the target where it is in the cycle now.
  const dots = $derived.by(() => {
    const show = engine.show;
    if (!p || !show) return [];
    const fx = expandUnits(show, pe.target.fixtures, 'Pan'), line = { spread: pe.spread, phase: pe.ownPhase }, speed = pe.speed;
    return fx.map((id, k) => {
      const xp = unitPosition(p, line, id, k, fx.length, now, speed, 'Pan');
      const xt = unitPosition(p, line, id, k, fx.length, now, speed, 'Tilt');
      return { id, x: X(layerValue(p, 'Pan', xp, rel) ?? none), y: Y(layerValue(p, 'Tilt', xt, rel) ?? none) };
    });
  });

  // ---- dragging
  let svg = $state<SVGSVGElement>();
  // off = where the grabbed thing sits minus where the pointer went down, so it never jumps.
  let drag: { kind: 'pt' | 'out' | 'in'; i: number; off: [number, number] } | null = null;
  function at(e: PointerEvent): [number, number] {
    const r = svg!.getBoundingClientRect();
    const u = (e.clientX - r.left - PAD) / Math.max(1, r.width - 2 * PAD);
    const w = 1 - (e.clientY - r.top - PAD) / Math.max(1, r.height - 2 * PAD);
    return [pe.denorm(Math.max(0, Math.min(1, u))), pe.denorm(Math.max(0, Math.min(1, w)))];
  }
  function grab(e: PointerEvent, kind: 'pt' | 'out' | 'in', i: number) {
    e.stopPropagation();
    if (drag || e.button !== 0 || !svg) return;
    if (kind === 'pt') pe.step = i;
    pe.frozenRange = pe.range;
    const [a, b] = at(e);
    const h = kind === 'pt' ? { pan: pan[i], tilt: tilt[i] } : kind === 'out' ? handles?.out : handles?.inn;
    drag = { kind, i, off: h ? [h.pan - a, h.tilt - b] : [0, 0] };
    startDrag(svg, e, { move, end: release });
  }
  const r2 = (v: number) => Math.round(v * 1000) / 1000;
  function move(e: PointerEvent) {
    if (!drag || !svg || !handles && drag.kind !== 'pt') return;
    const [a0, b0] = at(e), a = a0 + drag.off[0], b = b0 + drag.off[1];
    if (drag.kind === 'pt') { pe.setPoint(drag.i, r2(a), r2(b)); return; }
    const h = handles!, i = h.i;
    if (drag.kind === 'out') {
      const dp = pan[h.nx] - pan[i], dt = tilt[h.nx] - tilt[i];
      if (Math.abs(dp) > 1e-4) pe.setEaseOf(i, 'Pan', 'accel', (3 * (a - pan[i])) / dp - 1);
      if (Math.abs(dt) > 1e-4) pe.setEaseOf(i, 'Tilt', 'accel', (3 * (b - tilt[i])) / dt - 1);
    } else {
      const dp = pan[i] - pan[h.pv], dt = tilt[i] - tilt[h.pv];
      if (Math.abs(dp) > 1e-4) pe.setEaseOf(i, 'Pan', 'decel', (3 * (pan[i] - a)) / dp - 1);
      if (Math.abs(dt) > 1e-4) pe.setEaseOf(i, 'Tilt', 'decel', (3 * (tilt[i] - b)) / dt - 1);
    }
  }
  function release() {
    if (!drag) return;
    drag = null;
    pe.frozenRange = null;
    pe.flush();
  }
  const grid = $derived(Array.from({ length: 7 }, (_, k) => PAD + ((k + 1) / 8) * (S - 2 * PAD)));
</script>

<svg bind:this={svg} width={S} height={S} viewBox="0 0 {S} {S}" class="pad" role="img"
  aria-label="Pan and Tilt of the phaser, {n} steps, {rel ? 'relative' : 'absolute'}">
  {#each grid as g}<line x1={g} x2={g} y1="0" y2={S} class="grid" /><line y1={g} y2={g} x1="0" x2={S} class="grid" />{/each}
  <line x1={S / 2} x2={S / 2} y1="0" y2={S} class="axis" /><line y1={S / 2} y2={S / 2} x1="0" x2={S} class="axis" />
  {#if rel}
    <path d="M{S / 2 - 6} {S / 2} h12 M{S / 2} {S / 2 - 6} v12" class="base" />
    {#if labels}<text x={S / 2 - 8} y={S - 26} class="t base-t" text-anchor="end">+ = base (cue / programmer)</text>{/if}
  {/if}
  <path d={path} class="line" />
  {#each pan as a, i}
    <circle cx={X(a)} cy={Y(tilt[i])} r={small ? 12 : 16} class="hit" role="slider" tabindex="-1" aria-label="Step {i + 1}"
      aria-valuenow={Math.round(a * 100)} onpointerdown={(e) => grab(e, 'pt', i)} />
    <circle cx={X(a)} cy={Y(tilt[i])} r={small ? 5 : 7} class="pt" class:on={sel === i || sel === null} pointer-events="none" />
    {#if !small}<text x={X(a) + 10} y={Y(tilt[i]) - 9} class="t pt-t" pointer-events="none">{i + 1}</text>{/if}
  {/each}
  <!-- Handles above the points, so a handle near its point can still be grabbed. -->
  {#if handles}
    {@const pi = handles.i}
    <line x1={X(pan[pi])} y1={Y(tilt[pi])} x2={X(handles.out.pan)} y2={Y(handles.out.tilt)} class="hl" />
    <line x1={X(pan[pi])} y1={Y(tilt[pi])} x2={X(handles.inn.pan)} y2={Y(handles.inn.tilt)} class="hl" />
    {#each [['out', handles.out, 'accel'], ['in', handles.inn, 'decel']] as const as [k, h, label]}
      <circle cx={X(h.pan)} cy={Y(h.tilt)} r="14" class="hit" role="slider" tabindex="-1" aria-label="{label} of step {pi + 1}" aria-valuenow={0}
        onpointerdown={(e) => grab(e, k, pi)} />
      <circle cx={X(h.pan)} cy={Y(h.tilt)} r="4" class="hd" pointer-events="none" />
      {#if labels}<text x={X(h.pan) + 7} y={Y(h.tilt) + 4} class="t hd-t" pointer-events="none">{label}</text>{/if}
    {/each}
  {/if}
  {#each dots as d (d.id)}
    <circle cx={d.x} cy={d.y} r={small ? 4 : 5} class="dot" pointer-events="none" />
    {#if labels}<text x={d.x + 7} y={d.y + 12} class="t dot-t" pointer-events="none">{String(d.id)}</text>{/if}
  {/each}
  {#if labels}
    <text x="8" y="16" class="t ax">Tilt ↑</text>
    <text x={S - 8} y={S - 8} class="t ax" text-anchor="end">Pan →</text>
    <text x={S - 8} y="16" class="t ax" text-anchor="end">{rel ? `±${Math.round(pe.range * 100)} %` : '0 … 100 %'} · {rel ? 'Rel' : 'Abs'}</text>
  {/if}
</svg>

<style>
  .pad { display: block; background: #0d0d0d; border: 1px solid #262626; touch-action: none; flex: none; }
  .grid { stroke: #1b1b1b; }
  .axis { stroke: #2c2c2c; }
  .base { stroke: var(--run, #7fb383); stroke-width: 2; fill: none; }
  .line { fill: none; stroke: var(--prog); stroke-width: 2; }
  .pt { fill: #0d0d0d; stroke: var(--sel); stroke-width: 2; }
  .pt.on { fill: var(--sel); }
  .hl { stroke: var(--sel); stroke-dasharray: 3 3; }
  .hd { fill: var(--sel); }
  .dot { fill: var(--phaser, #b79be8); }
  .hit { fill: transparent; cursor: grab; outline: none; }
  .t { font-family: var(--mono, 'JetBrains Mono', monospace); font-size: 10px; }
  .pt-t, .hd-t { fill: var(--sel); font-size: 11px; }
  .dot-t { fill: var(--phaser, #b79be8); }
  .base-t { fill: var(--run, #7fb383); }
  .ax { fill: #8f8f8f; }
</style>
