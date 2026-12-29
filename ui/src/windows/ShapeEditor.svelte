<script lang="ts">
  import { scrollbar } from '../lib/scrollbar';
  // Shape editor (MA3 2.4, boards 20A/20B). Large: curve with handles + the
  // step sheet with curve presets + optional parts. Medium: curve, steps,
  // curve presets. Small: the curve with handles only. Edits go to the
  // engine as put_shape; every phaser linked to the shape follows.
  import { engine } from '../lib/engine.svelte';
  import { shapeEdit as se } from '../lib/shapeEdit.svelte';
  import { shapePath, shapePoints } from '../lib/shapeCurve';
  import { CURVES, curveName } from '../lib/shapes';
  import { sizeClass, cellsContext, layoutPx } from '../lib/winSize';
  import { startDrag } from '../lib/drag';
  import type { StepField } from '../lib/types';
  import PickDropdown from '../components/PickDropdown.svelte';
  import { holdAction } from '../lib/swipey.svelte';
  import Icon from '../components/Icon.svelte';

  let rawW = $state(0), rawH = $state(0);
  // Layout choices follow grid cells, so they match on every screen (lib/winSize layoutPx).
  const winCells = cellsContext();
  const W = $derived(layoutPx(winCells, rawW, 0).w);
  const H = $derived(layoutPx(winCells, 0, rawH).h);
  const mode = $derived(sizeClass(W, H));
  const sh = $derived(se.shape);
  const sel = $derived(se.sel);
  // Phasers (presets, cues) linked to this shape.
  const usedBy = $derived.by(() => {
    const show = engine.show, id = se.id;
    if (!show || id === null) return '';
    const pr = show.presets.filter((p) => p.content.shape === id).length;
    const cues = show.sequences.reduce((n, s) => n + s.cues.reduce((m, c) => m + c.lines.filter((l) => 'phaser' in l.content && l.content.phaser.shape === id).length, 0), 0);
    return `${pr} preset${pr === 1 ? '' : 's'} · ${cues} cue line${cues === 1 ? '' : 's'}`;
  });

  // ---- curve
  let cw = $state(0), ch = $state(0);
  const PAD = 14;
  const X = (x: number) => PAD + x * Math.max(1, cw - 2 * PAD);
  const Y = (v: number) => PAD + (1 - v) * Math.max(1, ch - 2 * PAD);
  const pts = $derived(sh ? shapePoints(sh) : []);
  const path = $derived(sh && cw > 0 && ch > 0 ? shapePath(sh, cw, ch, PAD, 200) : '');
  // Handles of the selected step in time × value: out = Accel (leaving), in = Decel (arriving).
  const handles = $derived.by(() => {
    if (!sh || pts.length < 2) return null;
    const n = pts.length, i = sel, s = sh.steps[i], nx = (i + 1) % n, pv = (i - 1 + n) % n;
    const t1 = i + 1 < n ? pts[i + 1].x : 1;
    const segOut = (t1 - pts[i].x) * s.transition, start = t1 - segOut;
    const prevStep = sh.steps[pv], t0 = pts[i].x, segIn = (t0 - (pv < i ? pts[pv].x : pts[pv].x - 1)) * prevStep.transition;
    const v = pts[i].v;
    return {
      out: { x: start + segOut / 3, y: v + ((1 + s.accel) * (pts[nx].v - v)) / 3, k: 'accel' as const, dv: pts[nx].v - v, at: start },
      inn: { x: t0 - segIn / 3, y: v - ((1 + s.decel) * (v - pts[pv].v)) / 3, k: 'decel' as const, dv: v - pts[pv].v, at: t0 },
    };
  });
  let svg = $state<SVGSVGElement>();
  function grab(e: PointerEvent, which: 'out' | 'inn') {
    e.stopPropagation();
    if (!svg || !handles) return;
    const h = handles[which];
    if (Math.abs(h.dv) < 1e-4) return;
    const v = pts[sel].v;
    startDrag(svg, e, {
      move: (ev: PointerEvent) => {
        const r = svg!.getBoundingClientRect();
        const y = 1 - (ev.clientY - r.top - PAD) / Math.max(1, r.height - 2 * PAD);
        const val = which === 'out' ? (3 * (y - v)) / h.dv - 1 : (3 * (v - y)) / h.dv - 1;
        se.setField(sel, h.k, val);
      },
      end: () => se.flush(),
    });
  }

  // ---- sheet
  const pct = (v: number) => Math.round(v * 100);
  function cell(i: number, k: StepField, text: string) {
    const n = parseFloat(text);
    if (!Number.isFinite(n)) return;
    se.setField(i, k, n / 100);
    se.flush();
  }
  const run = (fn: () => void) => { fn(); se.flush(); };
  function opt(k: 'bpm' | 'measure' | 'nshot', text: string) { se.setOpt(k, text.trim() ? parseFloat(text) : null); se.flush(); }
  const DIRS = [null, 'forward', 'backward', 'alternate'] as const;
  // Direction: tap = next, hold or right-click = the list.
  let dirAt = $state<DOMRect | null>(null);
  let holdAt: DOMRect | null = null;
</script>

{#snippet curve()}
  <div class="plot" bind:clientWidth={cw} bind:clientHeight={ch}>
    {#if sh}
      <svg bind:this={svg} width={cw} height={ch} role="img" aria-label="Shape {sh.name}, {sh.steps.length} steps">
        {#each [0.25, 0.5, 0.75] as g}<line x1={X(0)} x2={X(1)} y1={Y(g)} y2={Y(g)} class="grid" /><line x1={X(g)} x2={X(g)} y1={Y(0)} y2={Y(1)} class="grid" />{/each}
        <path d={path} class="line" />
        {#if handles}
          {#each [handles.out, handles.inn] as h, k}
            <line x1={X(h.at)} y1={Y(pts[sel].v)} x2={X(h.x)} y2={Y(h.y)} class="hl" />
            <circle cx={X(h.x)} cy={Y(h.y)} r="4" class="hd" />
            <circle cx={X(h.x)} cy={Y(h.y)} r="13" class="hit" role="slider" tabindex="-1" aria-label="{h.k} of step {sel + 1}" aria-valuenow={0}
              onpointerdown={(e) => grab(e, k ? 'inn' : 'out')} />
            {#if mode !== 'small'}<text x={X(h.x) + (k ? -7 : 7)} y={Y(h.y) + (k ? 14 : -6)} class="t" text-anchor={k ? 'end' : 'start'}>{h.k} {pct(sh.steps[sel][h.k])} %</text>{/if}
          {/each}
        {/if}
        {#each pts as p, i}
          <circle cx={X(p.x)} cy={Y(p.v)} r="14" class="hit" role="button" tabindex="-1" aria-label="Step {i + 1}" onpointerdown={() => (se.step = i)} />
          <circle cx={X(p.x)} cy={Y(p.v)} r="6" class="pt" class:on={i === sel} pointer-events="none" />
        {/each}
      </svg>
    {/if}
  </div>
{/snippet}

{#snippet steps(withCurve: boolean)}
  <table>
    <thead><tr><th>Step</th><th>Width</th><th>Trans</th><th>Accel</th><th>Decel</th>{#if withCurve}<th>Curve</th>{/if}</tr></thead>
    <tbody>
      {#each sh?.steps ?? [] as s, i}
        <tr class:lrn={i === sel} onclick={() => (se.step = i)}>
          <td class="m">{i + 1}</td>
          {#each ['width', 'transition', 'accel', 'decel'] as const as k}
            <td class="m">
              {#if i === sel}
                <input class="m cell" type="number" step={k === 'width' ? 25 : 10} value={pct(s[k])} aria-label="Step {i + 1} {k}" onchange={(e) => cell(i, k, e.currentTarget.value)} />
              {:else}{pct(s[k])}{k === 'width' || k === 'transition' ? ' %' : ''}{/if}
            </td>
          {/each}
          {#if withCurve}<td>{curveName(s)}</td>{/if}
        </tr>
      {/each}
    </tbody>
  </table>
{/snippet}

{#snippet curves()}
  <div class="row">
    {#each CURVES as c}
      <button type="button" class="chip" class:on={sh && curveName(sh.steps[sel]) === c.name} onclick={() => run(() => se.curve(sel, c.name))}>{c.name}</button>
    {/each}
  </div>
{/snippet}

<div class="se {mode}" bind:clientWidth={rawW} bind:clientHeight={rawH}>
  <div class="sub">
    <button type="button" class="chip" aria-label="Previous shape" onclick={() => se.cycle(-1)}><Icon n="left" /></button>
    <b class="nm">{sh ? `${sh.id} ${sh.name}` : 'No shape'}</b>
    <button type="button" class="chip" aria-label="Next shape" onclick={() => se.cycle(1)}><Icon n="right" /></button>
    {#if mode !== 'small' && sh}<span class="dim">{sh.steps.length} steps · {usedBy}</span>{/if}
    {#if sh?.lock}<button type="button" class="chip lk" title="Locked: tap to unlock, or Copy Shape {sh.id} to change a copy" onclick={() => se.setLock(false)}><Icon n="lock" />{mode === 'small' ? '' : ' Locked'}</button>{/if}
  </div>
  {#if !sh}
    <div class="dim empty">No shapes in this show. Store Shape 1 stores the edited phaser's curves as a shape.</div>
  {:else if mode === 'small'}
    {@render curve()}
  {:else if mode === 'medium'}
    {@render curve()}
    <div class="scroll" use:scrollbar inert={sh.lock}>{@render steps(false)}{@render curves()}</div>
  {:else}
    <div class="lg">
      <div class="left">
        {@render curve()}
        <div class="row" inert={sh.lock}>
          <button type="button" class="chip" onclick={() => run(() => se.addStep())}>+ Step</button>
          <button type="button" class="chip" disabled={sh.steps.length <= 1} onclick={() => run(() => se.deleteStep())}>− Step</button>
          <button type="button" class="chip" class:on={se.link} onclick={() => (se.link = !se.link)}>Link steps</button>
          <button type="button" class="chip" disabled={sh.steps.length !== 2} onclick={() => run(() => se.symmetric(sel))}>Make other symmetrical</button>
          <button type="button" class="chip" onclick={() => se.revert()}>Revert</button>
        </div>
      </div>
      <div class="right scroll" inert={sh.lock}>
        {@render steps(true)}
        <div class="lbl dim">CURVE OF STEP {sel + 1}</div>
        {@render curves()}
        <div class="lbl dim">ALSO IN THE SHAPE (copied into a phaser when it links)</div>
        <div class="opts">
          <label class="tile"><span class="n">SPEED BPM</span><input class="m" type="number" min="0" placeholder="–" value={sh.bpm ?? ''} onchange={(e) => opt('bpm', e.currentTarget.value)} /></label>
          <label class="tile"><span class="n">MEASURE beats</span><input class="m" type="number" min="0" placeholder="–" value={sh.measure ?? ''} onchange={(e) => opt('measure', e.currentTarget.value)} /></label>
          <label class="tile"><span class="n">NSHOT</span><input class="m" type="number" min="0" placeholder="–" value={sh.nshot ?? ''} onchange={(e) => opt('nshot', e.currentTarget.value)} /></label>
          <button type="button" class="tile" onclick={() => run(() => se.setDirection(DIRS[(DIRS.indexOf(sh.direction ?? null) + 1) % DIRS.length]))}
            onpointerdown={(e) => (holdAt = e.currentTarget.getBoundingClientRect())} use:holdAction={() => (dirAt = holdAt)}>
            <span class="n">DIRECTION</span><span class="l">{sh.direction ?? '–'}</span></button>
          <div class="tile"><span class="n">ATTRIBUTES</span><span class="l">{sh.attributes?.length ? sh.attributes.join(' + ') : 'Any (generic)'}</span></div>
          <div class="tile"><span class="n">USED BY</span><span class="l">{usedBy}</span></div>
        </div>
      </div>
    </div>
  {/if}
</div>

{#if dirAt && se.shape}
  <PickDropdown at={dirAt} onclose={() => (dirAt = null)} spec={() => ({ title: 'Direction', numbers: false,
    choices: DIRS.map((d) => ({ words: d ?? '-', no: '', name: d ?? 'None', on: (se.shape?.direction ?? null) === d })),
    onpick: (w) => w && run(() => se.setDirection(w === '-' ? null : (w as 'forward' | 'backward' | 'alternate'))) })} />
{/if}

<style>
  .se { height: 100%; display: flex; flex-direction: column; min-height: 0; }
  .sub { height: 28px; flex: none; display: flex; align-items: center; gap: 6px; padding: 0 6px; font-size: 11px; white-space: nowrap; overflow: hidden; }
  .nm { color: var(--bright); }
  .plot { flex: 1; min-height: 60px; position: relative; padding: 0 6px 6px; }
  .plot svg { position: absolute; inset: 0; }
  .lg { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 6px; padding: 0 6px 6px; }
  .left { display: flex; flex-direction: column; gap: 4px; min-height: 0; }
  .left .plot { padding: 0; }
  .right { min-height: 0; }
  .scroll { overflow: auto; }
  .medium .scroll { flex: none; max-height: 50%; padding: 0 6px 6px; }
  .row { display: flex; flex-wrap: wrap; gap: 2px; padding: 3px 0; }
  .chip { height: 26px; padding: 0 8px; background: var(--tile); border: 1px solid var(--tile-line); border-radius: 2px; font-size: 11px; }
  [inert] { opacity: .55; }
  .chip.lk { margin-left: auto; display: inline-flex; align-items: center; gap: 4px; }
  .chip.on { border-color: var(--sel-line); color: var(--sel); background: var(--sel-bg); }
  .lbl { font-size: 10px; padding: 6px 0 2px; }
  .opts { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 2px; }
  .opts .tile { height: 40px; display: flex; flex-direction: column; justify-content: space-between; }
  .opts input { width: 100%; background: transparent; border: 0; color: var(--bright); font-size: 12px; padding: 0; }
  table { width: 100%; border-collapse: collapse; font-size: 12px; }
  th { text-align: left; font-weight: 500; color: var(--dim, #8f8f8f); padding: 3px 6px; font-size: 11px; }
  td { padding: 3px 6px; border-top: 1px solid #1f1f1f; white-space: nowrap; }
  tr.lrn td { background: #1f1c12; color: var(--sel); }
  .cell { width: 60px; height: 22px; background: #0f0f0f; border: 1px solid #444; color: var(--bright); padding: 0 4px; }
  .grid { stroke: #1f1f1f; }
  .line { fill: none; stroke: var(--prog); stroke-width: 2; }
  .pt { fill: #0d0d0d; stroke: var(--sel); stroke-width: 2; }
  .pt.on { fill: var(--sel); }
  .hl { stroke: var(--sel); stroke-dasharray: 3 3; }
  .hd { fill: var(--sel); }
  .hit { fill: transparent; cursor: grab; outline: none; }
  .t { fill: var(--sel); font-size: 10px; font-family: var(--mono, monospace); }
  .empty { padding: 10px; font-size: 12px; }
</style>
