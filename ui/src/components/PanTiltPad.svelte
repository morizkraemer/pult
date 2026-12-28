<script lang="ts">
  // 2D phaser pad (board 19A/19B): Pan → and Tilt ↑ of the edited layer.
  // Points are steps: tap selects, drag moves. The selected point shows its
  // Accel / Decel as Bezier handles, one axis per attribute: a step's fade
  // per attribute is a cubic Hermite, which is a Bezier whose inner control
  // points sit at P + (1 + accel) · (next − P) / 3 (MA3 Proportional) or at
  // the straight third plus a free offset (MA3 Free), so the handles show
  // and set exactly what the engine draws (pe.handlesAt / pe.dragHandle). Purple dots: where each fixture is
  // now (its phase). Relative: the middle is the base position (green).
  import { startDrag } from '../lib/drag';
  import { phaserEdit as pe } from '../lib/phaserEdit.svelte';
  import { layerValue, unitPosition } from '../lib/phaser';
  import { expandSlots, typeOf } from '../lib/fixtureId';
  import { engine } from '../lib/engine.svelte';
  import type { FixtureId, Phaser } from '../lib/types';

  let { size, now, small = false }: { size: number; now: number; small?: boolean } = $props();

  const p = $derived(pe.phaser);
  const rel = $derived(pe.relative);
  const S = $derived(Math.max(60, size));
  // Labels only where there is room for them.
  const labels = $derived(!small && S >= 320);
  const PAD = $derived(small ? 8 : 14);
  // MA3 Values Abs+Rel: both layers on one absolute plane, zoomed to what is drawn.
  const both = $derived(pe.both);
  const box = $derived.by(() => {
    if (!both || !p) return { cx: 0.5, cy: 0.5, half: 0.5 };
    const xs: number[] = [], ys: number[] = [];
    for (const q of [...absPts, ...relPts]) { xs.push(q.x); ys.push(q.y); }
    for (const [x, y] of bothPath) { xs.push(x); ys.push(y); }
    if (!xs.length) return { cx: 0.5, cy: 0.5, half: 0.5 };
    const lx = Math.min(...xs), hx = Math.max(...xs), ly = Math.min(...ys), hy = Math.max(...ys);
    const half = Math.min(0.5, Math.max(0.08, (Math.max(hx - lx, hy - ly) / 2) * 1.3));
    return { cx: (lx + hx) / 2, cy: (ly + hy) / 2, half };
  });
  const nx = (v: number) => (both ? (v - box.cx) / (2 * box.half) + 0.5 : pe.norm(v));
  const ny = (v: number) => (both ? (v - box.cy) / (2 * box.half) + 0.5 : pe.norm(v));
  const X = (v: number) => PAD + nx(v) * (S - 2 * PAD);
  const Y = (v: number) => PAD + (1 - ny(v)) * (S - 2 * PAD);
  const pan = $derived(pe.valuesOf('Pan'));
  const tilt = $derived(pe.valuesOf('Tilt'));
  const n = $derived(pan.length);
  // An axis the phaser does not move sits at its base: 0 relative, else where the fixtures point.
  const nonePan = $derived(pe.baseOf('Pan')), noneTilt = $derived(pe.baseOf('Tilt'));

  // Abs+Rel: the absolute points (filled), the relative ones (hollow, at absolute + offset) and the path they make together.
  const hasIn = (rel: boolean) => (i: number) => !!p && (['Pan', 'Tilt'] as const).some((a) => {
    const st = p.steps[i];
    if (!st) return false;
    if (p.mode === 'relative') return rel && st.values[a] !== undefined;
    return (rel ? st.relative?.[a] : st.values[a]) !== undefined;
  });
  const absPts = $derived.by(() => {
    if (!both || !p) return [];
    const ap = pe.valuesIn('Pan', false), at = pe.valuesIn('Tilt', false), own = hasIn(false);
    return ap.map((x, i) => ({ i, x, y: at[i], shown: own(i) }));
  });
  const relPts = $derived.by(() => {
    if (!both || !p) return [];
    const rp = pe.valuesIn('Pan', true), rt = pe.valuesIn('Tilt', true), own = hasIn(true);
    return absPts.map((a, i) => ({ i, x: a.x + rp[i], y: a.y + rt[i], ax: a.x, ay: a.y, shown: own(i), absShown: a.shown }));
  });
  const bothPath = $derived.by(() => {
    if (!both || !p) return [] as [number, number][];
    const flat = { ...p, size: 1 } as Phaser, bp = pe.baseAbs('Pan'), bt = pe.baseAbs('Tilt'), out: [number, number][] = [];
    for (let k = 0; k <= 240; k++) {
      const x = k / 240;
      out.push([(layerValue(flat, 'Pan', x, false) ?? bp) + (layerValue(flat, 'Pan', x, true) ?? 0), (layerValue(flat, 'Tilt', x, false) ?? bt) + (layerValue(flat, 'Tilt', x, true) ?? 0)]);
    }
    return out;
  });
  const path = $derived.by(() => {
    if (!p) return '';
    if (both) return bothPath.map(([a, b], k) => `${k ? 'L' : 'M'}${X(a).toFixed(1)} ${Y(b).toFixed(1)}`).join('') + 'Z';
    const flat = { ...p, size: 1 } as Phaser;
    let d = '';
    const N = 240;
    for (let k = 0; k <= N; k++) {
      const a = layerValue(flat, 'Pan', k / N, rel) ?? nonePan, b = layerValue(flat, 'Tilt', k / N, rel) ?? noneTilt;
      d += `${k ? 'L' : 'M'}${X(a).toFixed(1)} ${Y(b).toFixed(1)}`;
    }
    return d + (pe.attrs.includes('Pan') && pe.attrs.includes('Tilt') ? 'Z' : '');
  });

  // Handles of the selected step: out = its Accel (leaving), in = its Decel (arriving).
  const sel = $derived(pe.selStep);
  const handles = $derived.by(() => {
    if (small || both || sel === null || n < 2) return null;
    const i = sel, h = pe.handlesAt(i);
    return { i, out: { pan: h.out.Pan, tilt: h.out.Tilt }, inn: { pan: h.inn.Pan, tilt: h.inn.Tilt },
      freeOut: !!(pe.freeAt(i, 'Pan') || pe.freeAt(i, 'Tilt')) };
  });
  // Where the two handles are drawn (px). A handle resting on its point
  // (Accel / Decel -100 %, the default) would be hidden under it, so it is
  // drawn as a hollow stub a little way towards the next / previous point,
  // ready to be pulled out. Two handles on top of each other (a two-point
  // phaser) sit side by side.
  const STUB = 26;
  const drawn = $derived.by(() => {
    if (!handles) return null;
    const i = handles.i, px = X(pan[i]), py = Y(tilt[i]);
    const one = (h: { pan: number; tilt: number }, to: number, side: number) => {
      let x = X(h.pan), y = Y(h.tilt), rest = false;
      if (Math.hypot(x - px, y - py) < 14) {
        let dx = X(pan[to]) - px, dy = Y(tilt[to]) - py;
        const len = Math.hypot(dx, dy);
        if (len < 1) { dx = side; dy = 0; } else { dx /= len; dy /= len; }
        x = px + dx * STUB; y = py + dy * STUB; rest = true;
      }
      return { x, y, rest };
    };
    const out = one(handles.out, (i + 1) % n, 1), inn = one(handles.inn, (i - 1 + n) % n, -1);
    if (Math.hypot(out.x - inn.x, out.y - inn.y) < 16) {
      // Push them apart, across the line from the point.
      let dx = out.x - px, dy = out.y - py;
      const len = Math.hypot(dx, dy) || 1;
      dx /= len; dy /= len;
      out.x += -dy * 10; out.y += dx * 10;
      inn.x -= -dy * 10; inn.y -= dx * 10;
    }
    return { px, py, out, inn };
  });

  // Live phase dots: each fixture of the target where it is in the cycle now.
  const dots = $derived.by(() => {
    const show = engine.show;
    if (!p || !show) return [];
    const { units: fx, count } = expandSlots(show, pe.target.fixtures, 'Pan'), line = { spread: pe.spread, phase: pe.ownPhase }, speed = pe.speed;
    // NShot over: the phaser lets go of the fixture, it sits at its base.
    const val = (a: string, x: number | undefined, r: boolean, id: FixtureId, ty?: string) => (x === undefined ? undefined : layerValue(p, a, x, r, id, ty));
    return fx.map(([id, k]) => {
      // In step with the output: the engine's clock, not the browser's.
      const xp = unitPosition(p, line, id, k, count, pe.previewTime('Pan', now, speed), speed, 'Pan', pe.previewShot('Pan'));
      const xt = unitPosition(p, line, id, k, count, pe.previewTime('Tilt', now, speed), speed, 'Tilt', pe.previewShot('Tilt'));
      const ty = typeOf(show, id);
      if (both) {
        const bp = pe.baseAbs('Pan'), bt = pe.baseAbs('Tilt');
        return { id, x: X((val('Pan', xp, false, id, ty) ?? bp) + (val('Pan', xp, true, id) ?? 0)), y: Y((val('Tilt', xt, false, id, ty) ?? bt) + (val('Tilt', xt, true, id) ?? 0)) };
      }
      return { id, x: X(val('Pan', xp, rel, id, ty) ?? nonePan), y: Y(val('Tilt', xt, rel, id, ty) ?? noneTilt) };
    });
  });

  // ---- dragging
  let svg = $state<SVGSVGElement>();
  // off = where the grabbed thing sits minus where the pointer went down, so it never jumps.
  // kind 'both' = MA3 Move Handles on a point: its two handles move opposite ways (a smooth turn).
  // kind 'group' = several picked points move together (MA3 Move Point on a selection);
  // 'abs' / 'rel' = a square of the Abs+Rel view (each edits its own layer).
  let drag: { kind: 'pt' | 'out' | 'in' | 'both' | 'group' | 'abs' | 'rel'; i: number; off: [number, number]; from?: [number, number]; h0?: ReturnType<typeof pe.handlesAt>; base?: [number, number] } | null = null;
  // Frozen while dragging so the Abs+Rel zoom does not run away under the finger.
  let frozenBox: { cx: number; cy: number; half: number } | null = null;
  function at(e: PointerEvent): [number, number] {
    const r = svg!.getBoundingClientRect();
    const u = Math.max(0, Math.min(1, (e.clientX - r.left - PAD) / Math.max(1, r.width - 2 * PAD)));
    const w = Math.max(0, Math.min(1, 1 - (e.clientY - r.top - PAD) / Math.max(1, r.height - 2 * PAD)));
    if (both) { const b = frozenBox ?? box; return [b.cx + (u - 0.5) * 2 * b.half, b.cy + (w - 0.5) * 2 * b.half]; }
    return [pe.denorm(u), pe.denorm(w)];
  }
  // ---- MA3 Select: tap toggles a point, a drag on the empty pad lassoes points.
  let lasso = $state<{ x0: number; y0: number; x1: number; y1: number } | null>(null);
  function bg(e: PointerEvent) {
    if (drag || e.button !== 0 || !svg || pe.tool !== 'select') return;
    const r = svg.getBoundingClientRect();
    lasso = { x0: e.clientX - r.left, y0: e.clientY - r.top, x1: e.clientX - r.left, y1: e.clientY - r.top };
    startDrag(svg, e, {
      move: (ev) => { if (lasso) lasso = { ...lasso, x1: ev.clientX - r.left, y1: ev.clientY - r.top }; },
      end: () => {
        const l = lasso;
        lasso = null;
        if (!l || Math.hypot(l.x1 - l.x0, l.y1 - l.y0) < 6) return;
        const [lx, hx] = [Math.min(l.x0, l.x1), Math.max(l.x0, l.x1)], [ly, hy] = [Math.min(l.y0, l.y1), Math.max(l.y0, l.y1)];
        const inside = (x: number, y: number) => x >= lx && x <= hx && y >= ly && y <= hy;
        const hit = both
          ? [...absPts.filter((q) => q.shown && inside(X(q.x), Y(q.y))), ...relPts.filter((q) => q.shown && inside(X(q.x), Y(q.y)))].map((q) => q.i)
          : pan.map((a, i) => i).filter((i) => inside(X(pan[i]), Y(tilt[i])));
        pe.pickOnly(hit);
      },
    });
  }
  function grab(e: PointerEvent, kind: 'pt' | 'out' | 'in' | 'abs' | 'rel', i: number) {
    e.stopPropagation();
    if (drag || e.button !== 0 || !svg) return;
    if ((kind === 'pt' || kind === 'abs' || kind === 'rel') && pe.tool === 'select') { pe.togglePick(i); return; }
    // Move Point on a point that is part of a bigger pick: all picked points move.
    const group = (kind === 'pt' || kind === 'abs' || kind === 'rel') && pe.tool === 'point' && pe.picked(i) && pe.pickedSteps.length > 1;
    if (kind === 'abs' || kind === 'rel') pe.layer = kind;
    if ((kind === 'pt' || kind === 'abs' || kind === 'rel') && !group) pe.step = i;
    pe.frozenRange = pe.range;
    frozenBox = both ? { ...box } : null;
    const [a, b] = at(e);
    if (group) {
      drag = { kind: 'group', i, off: [0, 0], from: [a, b] };
    } else if (kind === 'abs' || kind === 'rel') {
      const q = kind === 'abs' ? absPts[i] : relPts[i];
      drag = { kind, i, off: [q.x - a, q.y - b], base: kind === 'rel' ? [relPts[i].ax, relPts[i].ay] : [0, 0] };
    } else if (kind === 'pt' && pe.tool === 'handles' && n > 1) {
      drag = { kind: 'both', i, off: [0, 0], from: [a, b], h0: pe.handlesAt(i) };
    } else {
      const h = kind === 'pt' ? { pan: pan[i], tilt: tilt[i] } : kind === 'out' ? handles?.out : handles?.inn;
      drag = { kind, i, off: h ? [h.pan - a, h.tilt - b] : [0, 0] };
    }
    startDrag(svg, e, { move, end: release });
  }
  const r2 = (v: number) => Math.round(v * 1000) / 1000;
  function move(e: PointerEvent) {
    if (!drag || !svg) return;
    const [a0, b0] = at(e), a = a0 + drag.off[0], b = b0 + drag.off[1];
    if (drag.kind === 'group') {
      const [fa, fb] = drag.from!;
      pe.moveBy(r2(a0 - fa), r2(b0 - fb));
      drag.from = [a0, b0];
      return;
    }
    if (drag.kind === 'abs' || drag.kind === 'rel') { pe.setPointIn(drag.i, drag.kind === 'rel', a - drag.base![0], b - drag.base![1]); return; }
    if (drag.kind === 'pt') { pe.setPoint(drag.i, r2(a), r2(b)); return; }
    if (drag.kind === 'both') {
      const [fa, fb] = drag.from!, h0 = drag.h0!, dp = a0 - fa, dt = b0 - fb;
      pe.dragHandle(drag.i, 'out', { Pan: h0.out.Pan + dp, Tilt: h0.out.Tilt + dt });
      pe.dragHandle(drag.i, 'in', { Pan: h0.inn.Pan - dp, Tilt: h0.inn.Tilt - dt });
      return;
    }
    pe.dragHandle(drag.i, drag.kind, { Pan: a, Tilt: b });
  }
  function release() {
    if (!drag) return;
    drag = null;
    frozenBox = null;
    pe.frozenRange = null;
    pe.flush();
  }
  const grid = $derived(Array.from({ length: 7 }, (_, k) => PAD + ((k + 1) / 8) * (S - 2 * PAD)));
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<svg bind:this={svg} width={S} height={S} viewBox="0 0 {S} {S}" class="pad" class:sel-tool={pe.tool === 'select'} role="img"
  aria-label="Pan and Tilt of the phaser, {n} steps, {both ? 'absolute and relative' : rel ? 'relative' : 'absolute'}" onpointerdown={bg}>
  {#each grid as g}<line x1={g} x2={g} y1="0" y2={S} class="grid" /><line y1={g} y2={g} x1="0" x2={S} class="grid" />{/each}
  <line x1={S / 2} x2={S / 2} y1="0" y2={S} class="axis" /><line y1={S / 2} y2={S / 2} x1="0" x2={S} class="axis" />
  {#if both}
    {@const bxy = [X(pe.baseAbs('Pan')), Y(pe.baseAbs('Tilt'))]}
    <path d="M{bxy[0] - 6} {bxy[1]} h12 M{bxy[0]} {bxy[1] - 6} v12" class="base" />
  {:else if rel}
    <path d="M{S / 2 - 6} {S / 2} h12 M{S / 2} {S / 2 - 6} v12" class="base" />
    {#if labels}<text x={S / 2 - 8} y={S - 26} class="t base-t" text-anchor="end">+ = base (cue / programmer)</text>{/if}
  {/if}
  <path d={path} class="line" />
  {#if both}
    <!-- MA3: filled square = absolute, hollow = relative, red line from a relative point to its absolute one; a ring = picked. -->
    {#each relPts as q (q.i)}{#if q.shown && q.absShown}<line x1={X(q.ax)} y1={Y(q.ay)} x2={X(q.x)} y2={Y(q.y)} class="link" />{/if}{/each}
    {#each [...absPts.map((q) => ({ ...q, k: 'abs' as const })), ...relPts.map((q) => ({ ...q, k: 'rel' as const }))] as q (q.k + q.i)}
      {#if q.shown}
        {@const h = small ? 4 : 6}
        <rect x={X(q.x) - 16} y={Y(q.y) - 16} width="32" height="32" class="hit" role="slider" tabindex="-1" aria-label="Step {q.i + 1} {q.k === 'abs' ? 'absolute' : 'relative'}"
          aria-valuenow={Math.round(q.x * 100)} onpointerdown={(e) => grab(e, q.k, q.i)} />
        {#if pe.picked(q.i)}<circle cx={X(q.x)} cy={Y(q.y)} r={h + 5} class="ring" pointer-events="none" />{/if}
        <rect x={X(q.x) - h} y={Y(q.y) - h} width={h * 2} height={h * 2} class="sq {q.k}" pointer-events="none" />
        {#if !small}<text x={X(q.x) + 10} y={Y(q.y) - 9} class="t pt-t" pointer-events="none">{q.i + 1}{q.k === 'rel' ? 'r' : ''}</text>{/if}
      {/if}
    {/each}
  {:else}
  {#each pan as a, i}
    {@const h = small ? 4 : 6}
    <rect x={X(a) - 16} y={Y(tilt[i]) - 16} width="32" height="32" class="hit" role="slider" tabindex="-1" aria-label="Step {i + 1}"
      aria-valuenow={Math.round(a * 100)} onpointerdown={(e) => grab(e, 'pt', i)} />
    {#if pe.picked(i)}<circle cx={X(a)} cy={Y(tilt[i])} r={h + 5} class="ring" pointer-events="none" />{/if}
    <rect x={X(a) - h} y={Y(tilt[i]) - h} width={h * 2} height={h * 2} class="sq {rel ? 'rel' : 'abs'}" pointer-events="none" />
    {#if !small}<text x={X(a) + 10} y={Y(tilt[i]) - 9} class="t pt-t" pointer-events="none">{i + 1}</text>{/if}
  {/each}
  {/if}
  <!-- Handles above the points, so a handle near its point can still be grabbed. -->
  {#if handles && drawn}
    {@const pi = handles.i}
    {#each [['out', drawn.out, 'accel'], ['in', drawn.inn, 'decel']] as const as [k, h, label]}
      <line x1={drawn.px} y1={drawn.py} x2={h.x} y2={h.y} class="hl" class:rest={h.rest} />
      <circle cx={h.x} cy={h.y} r="17" class="hit" role="slider" tabindex="-1" aria-label="{label} of step {pi + 1}" aria-valuenow={0}
        onpointerdown={(e) => grab(e, k, pi)} />
      <circle cx={h.x} cy={h.y} r="7" class="hd" class:rest={h.rest} pointer-events="none" />
      {#if labels}<text x={h.x + (h.x >= drawn.px ? 11 : -11)} y={h.y + (h.y >= drawn.py ? 14 : -8)} text-anchor={h.x >= drawn.px ? 'start' : 'end'}
        class="t hd-t" pointer-events="none">{label}{handles.freeOut ? ' F' : ''}</text>{/if}
    {/each}
  {/if}
  {#each dots as d (d.id)}
    <circle cx={d.x} cy={d.y} r={small ? 4 : 5} class="dot" pointer-events="none" />
    {#if labels}<text x={d.x + 7} y={d.y + 12} class="t dot-t" pointer-events="none">{String(d.id)}</text>{/if}
  {/each}
  {#if lasso}<rect x={Math.min(lasso.x0, lasso.x1)} y={Math.min(lasso.y0, lasso.y1)} width={Math.abs(lasso.x1 - lasso.x0)} height={Math.abs(lasso.y1 - lasso.y0)} class="lasso" pointer-events="none" />{/if}
  {#if labels}
    <text x="8" y="16" class="t ax">Tilt ↑</text>
    <text x={S - 8} y={S - 8} class="t ax" text-anchor="end">Pan →</text>
    <text x={S - 8} y="16" class="t ax" text-anchor="end">{both ? `${Math.round(box.half * 200)} % wide · Abs+Rel` : `${rel ? `±${Math.round(pe.range * 100)} %` : '0 … 100 %'} · ${rel ? 'Rel' : 'Abs'}`}</text>
  {/if}
</svg>

<style>
  .pad { display: block; background: #0d0d0d; border: 1px solid #262626; touch-action: none; flex: none; }
  .grid { stroke: #1b1b1b; }
  .axis { stroke: #2c2c2c; }
  .base { stroke: var(--run, #7fb383); stroke-width: 2; fill: none; }
  .line { fill: none; stroke: var(--prog); stroke-width: 2; }
  .sq { stroke: var(--sel); stroke-width: 2; }
  .sq.abs { fill: var(--sel); }
  .sq.rel { fill: #0d0d0d; }
  .ring { fill: none; stroke: var(--sel); stroke-width: 1.5; }
  .link { stroke: var(--prog); stroke-width: 1.5; }
  .lasso { fill: rgba(255, 214, 10, .08); stroke: var(--sel); stroke-dasharray: 4 3; }
  .sel-tool { cursor: crosshair; }
  .hl { stroke: var(--sel); stroke-width: 1.5; }
  .hl.rest { stroke-dasharray: 3 3; opacity: .7; }
  .hd { fill: var(--sel); stroke: #0d0d0d; stroke-width: 1.5; }
  .hd.rest { fill: #0d0d0d; stroke: var(--sel); stroke-dasharray: 3 2; }
  .dot { fill: var(--phaser, #b79be8); }
  .hit { fill: transparent; cursor: grab; outline: none; }
  .t { font-family: var(--mono, 'JetBrains Mono', monospace); font-size: 10px; }
  .pt-t, .hd-t { fill: var(--sel); font-size: 11px; }
  .dot-t { fill: var(--phaser, #b79be8); }
  .base-t { fill: var(--run, #7fb383); }
  .ax { fill: #8f8f8f; }
</style>
