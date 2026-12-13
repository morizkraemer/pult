<script lang="ts">
  // The executors of the current page with faders, and the grand master.
  import { engine } from '../lib/engine.svelte';
  import { pageExecutors } from '../lib/executors';
  import ExecutorStrip from '../components/ExecutorStrip.svelte';
  import Fader from '../components/Fader.svelte';
  import { tick } from 'svelte';
  import { rights } from '../lib/rights.svelte';
  import { dragRing, gridWidth, ringDrag, rings, type ShownRing } from '../lib/ring.svelte';
  import KnobExec from '../components/KnobExec.svelte';
  import StripKey from '../components/StripKey.svelte';
  import PlaybackLabels from './PlaybackLabels.svelte';
  import { execView, type ExecView } from '../lib/executors';
  import { extraLabel, pickController, playbackModel, KNOB_FNS, type Cell, type PlaybackCol } from '../lib/controllers';
  import type { WindowSettings } from '../lib/layout';
  import { COMMAND_KEYS, CONTROLLER_KEYS } from '../lib/commandKeys';

  let { settings = {} }: { settings?: WindowSettings } = $props();
  // The strips of a controller (Menu > Controllers), in its order and
  // shape: knobs above the executor (a second function of it: Speed, Rate,
  // Master, or knobs of their own executors), its keys, its fader; a knob
  // bank on the right. Without a controller: executors 1-10 as before.
  const ctl = $derived(pickController(engine.show, settings.controller ?? 'first'));
  const model = $derived(ctl ? playbackModel(ctl) : null);

  const snap = $derived(engine.snap);
  const page = $derived(snap?.state.page ?? 1);
  const execs = $derived(!engine.show ? [] : model ? model.cols.map((c) => execView(engine.show!, snap, page, c.slot)) : pageExecutors(engine.show, snap, page, 10));
  const colOf = (slot: number): PlaybackCol | undefined => model?.cols.find((c) => c.slot === slot);
  const view = (slot: number) => execView(engine.show!, snap, page, slot);
  const seqOf = (x: ExecView) => (x.exec && typeof x.exec.assignment === 'object' && 'sequence' in x.exec.assignment ? x.exec.assignment.sequence : null);
  const times = (v: number) => `x${(v * 2).toFixed(2)}`;
  /** A knob as a second function of the strip executor. */
  function second(x: ExecView, func: 'speed' | 'rate' | 'master') {
    const fn = KNOB_FNS.find((f) => f.id === func)!.short;
    if (func === 'master') return { fn, value: x.level, text: (v: number) => `${Math.round(v * 100)}%`, set: (v: number) => engine.fire({ cmd: 'fader', page, slot: x.slot, value: v }) };
    const seq = seqOf(x);
    const value = seq == null ? 0.5 : (func === 'speed' ? snap?.state.seq_speed : snap?.state.seq_rate)?.[String(seq)] ?? 0.5;
    return { fn, value, text: times, set: (v: number) => engine.fire({ cmd: 'exec_knob', page, slot: x.slot, func, value: v }) };
  }
  const labelCols = $derived(execs.map((x) => {
    const c = colOf(x.slot);
    const fns = [...(c?.above ?? []), ...(c?.below ?? [])].flatMap((k) => (k.kind === 'fn' ? [second(x, k.func)] : k.kind === 'own-knob' ? [{ fn: view(k.slot).name || `${page}.${k.slot}`, value: view(k.slot).level, text: (v: number) => `${Math.round(v * 100)}%`, set: () => {} }] : []));
    const pads = [...(c?.above ?? []), ...(c?.below ?? [])].flatMap((k) => (k.kind === 'own-key' ? [view(k.slot)] : []));
    return { x, knobs: fns, keys: c ? c.keys : 3, pads };
  }));
  // Too short for knobs, keys and a usable fader: the slim labels instead of a clipped console.
  let OH = $state(0);
  const fullNeeds = $derived(model ? 190 + Math.max(0, ...model.cols.map((c) => [...c.above, ...c.below].reduce((n, k) => n + (k.kind === 'own-key' ? 30 : 52), 0))) : 160);
  const slim = $derived(settings.display === 'labels' || (OH > 0 && OH < fullNeeds));

  // Size rules (board 15C): keys need about 40 px each, so narrow executors
  // keep fewer (the first ones, Go first); below 48 px an executor shows
  // only label and fader; below 44 px the window shows as many as fit and
  // ◀ ▶ shift through the rest.
  let W = $state(0);
  let H = $state(0);
  // Short windows: the master column drops its LCD and shrinks its keys so
  // the grand master fader keeps a usable track.
  const short = $derived(H > 0 && H < 300);
  const gmW = $derived(W < 560 ? 64 : 100);
  const bankW = $derived(model?.bank.length && W > 500 ? model.bankCols * 60 + 6 : 0);
  const extrasW = $derived(model?.extras.length && W > 640 ? 104 : 0);
  // An extra tapped on screen does what its control does (command keys, pages, blackout).
  function extraTap(p: string) {
    if (p.startsWith('key:')) [...COMMAND_KEYS, ...CONTROLLER_KEYS].find((k) => k.l === p.slice(4))?.act();
    else if (p === 'page_next' || p === 'page_prev') engine.fire({ cmd: 'page', page: Math.max(1, page + (p === 'page_next' ? 1 : -1)) });
    else if (p.startsWith('page:')) engine.fire({ cmd: 'page', page: Number(p.slice(5)) });
    else if (p === 'blackout') engine.fire({ cmd: 'blackout', on: !snap?.state.blackout });
  }
  const tappable = (p: string) => p.startsWith('key:') || p.startsWith('page') || p === 'blackout';
  const avail = $derived(Math.max(0, W - gmW - bankW - extrasW - 8));
  const fit = $derived(Math.max(1, Math.min(execs.length, Math.floor((avail + 2) / 46))));
  let first = $state(0);
  const start = $derived(Math.min(first, Math.max(0, execs.length - fit)));
  const shown = $derived(execs.slice(start, start + fit));
  const per = $derived(shown.length ? (avail - 2 * (shown.length - 1)) / shown.length : 0);
  // Knob cells: dials 64-96 px, fewer (tiles) when the window is short.
  const cellsMax = $derived(Math.max(0, ...(model?.cols ?? []).map((c) => c.above.filter((k) => k.kind !== 'own-key').length)));
  const keyCellsMax = $derived(Math.max(0, ...(model?.cols ?? []).map((c) => c.above.length + c.below.length - c.above.filter((k) => k.kind !== 'own-key').length)));
  const knobRoom = $derived(Math.max(0, H - 200 - keyCellsMax * 42));
  const knobH = $derived(cellsMax ? Math.max(48, Math.min(96, knobRoom / cellsMax)) : 0);
  const knobDial = $derived(knobH >= 64);
  const knobSize = $derived(per < 70 ? 'S' : per < 110 || knobH < 90 ? 'M' : 'L');
  const keysFit = $derived(per >= 160 ? 4 : per >= 120 ? 3 : per >= 84 ? 2 : per >= 48 ? 1 : 0);
  const keysShown = (slot: number) => Math.min(keysFit, colOf(slot)?.keys ?? 4);

  // Controller rings on the faders (dragged here from a Button executors
  // window): a box around the executors their pads and faders play.
  const ringsF = $derived(rings(engine.show).filter((r) => r.area === 'faders'));
  // Keep the first ring in view (◀ ▶ shift), not while it is dragged.
  $effect(() => {
    const r = ringsF[0];
    if (!r || ringDrag.active || fit >= execs.length) return;
    const i = execs.findIndex((x) => x.slot === r.origin);
    if (i < 0) return;
    const last = Math.min(execs.length, i + r.cols) - 1;
    if (i < start) first = i;
    else if (last >= start + fit) first = Math.max(0, last - fit + 1);
  });
  let stripsEl = $state<HTMLDivElement>();
  let boxes = $state<{ r: ShownRing; left: number; width: number; handle: boolean }[]>([]);
  $effect(() => {
    // Measured after the strips are drawn for this size and range.
    void [shown, W, H];
    const list = ringsF;
    tick().then(() => {
      if (!stripsEl) return;
      const base = stripsEl.getBoundingClientRect();
      const at = (slot: number) => stripsEl!.querySelector<HTMLElement>(`[data-fslot="${slot}"]`)?.getBoundingClientRect();
      boxes = list.flatMap((r) => {
        const slots = Array.from({ length: r.cols }, (_, i) => r.origin + i).filter((sl) => at(sl));
        if (!slots.length) return [];
        const a = at(slots[0])!, b = at(slots[slots.length - 1])!;
        return [{ r, left: a.left - base.left, width: b.right - a.left, handle: slots.includes(r.origin + r.cols - 1) }];
      });
    });
  });
</script>

{#snippet cell(k: Cell, x: ExecView)}
  {#if k.kind === 'own-key'}<StripKey x={view(k.slot)} {page} small={per < 70} />
  {:else}
    <div class="krow" style="height:{knobH}px">
      {#if k.kind === 'fn'}<KnobExec {x} {page} look={knobDial ? 'dial' : 'tile'} size={knobSize} second={second(x, k.func)} />
      {:else}<KnobExec x={view(k.slot)} {page} look={knobDial ? 'dial' : 'tile'} size={knobSize} />{/if}
    </div>
  {/if}
{/snippet}

<div class="pbw" bind:clientHeight={OH}>
{#if slim}
  <PlaybackLabels cols={labelCols} />
{:else}
<div class="strips" bind:this={stripsEl} bind:clientWidth={W} bind:clientHeight={H}>
  {#each shown as x (x.slot)}
    {@const c = colOf(x.slot)}
    {#if c && (c.above.length || c.below.length) && engine.show}
      <div class="kcol">
        {#each c.above as k}{@render cell(k, x)}{/each}
        <ExecutorStrip {x} {page} keysShown={keysShown(x.slot)} />
        {#each c.below as k}{@render cell(k, x)}{/each}
      </div>
    {:else}<ExecutorStrip {x} {page} keysShown={keysShown(x.slot)} />{/if}
  {/each}
  {#if model?.bank.length && engine.show && W > 500}
    <div class="bank" style="grid-template-columns:repeat({model.bankCols}, 58px)">
      {#each model.bank as b (b.slot)}
        {#if b.turn}<div class="bk"><KnobExec x={view(b.slot)} {page} look="tile" size="S" /></div>
        {:else}<StripKey x={view(b.slot)} {page} small />{/if}
      {/each}
    </div>
  {/if}
  {#if extrasW && model}
    <div class="extras">
      {#each model.extras as e}
        <button type="button" class="ex" disabled={!tappable(e.play)} onclick={() => extraTap(e.play)}>
          <span class="m en">{e.name}</span><span class="ef">{extraLabel(e.play)}</span>
        </button>
      {/each}
    </div>
  {/if}
  <div class="gm" class:short style="width:{gmW}px">
    {#if fit < execs.length}
      <div class="shift">
        <button type="button" class="tile c" disabled={start === 0} aria-label="Earlier executors" onclick={() => (first = Math.max(0, start - fit))}>◀</button>
        <button type="button" class="tile c" disabled={start + fit >= execs.length} aria-label="Later executors" onclick={() => (first = start + fit)}>▶</button>
      </div>
      <span class="m dim rng">{page}.{shown[0]?.slot}–{shown[shown.length - 1]?.slot}</span>
    {/if}
    <button type="button" class="tile c bo" class:on={snap?.state.blackout} onclick={() => engine.fire({ cmd: 'blackout', on: !snap?.state.blackout })}>B.O.</button>
    {#if short}<span class="m dim gml">Grand</span>{:else}<div class="lcd"><span class="m dim" style="font-size:9px">MASTER</span><span>Grand</span></div>{/if}
    <Fader value={snap?.state.grand_master ?? 1} onChange={(v) => engine.fire({ cmd: 'grand_master', value: v })} label="Grand master" />
  </div>
  {#each boxes as b (b.r.device)}
    <div class="ring" class:idle={!(snap?.input?.ring_on ?? []).includes(b.r.device)} class:drag={ringDrag.active && ringDrag.device === b.r.device}
      style="left:{b.left - 2}px;width:{b.width + 4}px;--rc:{b.r.color}">
      {#if b.handle}
        <span class="tag" role="slider" tabindex="-1" aria-label="Move the {b.r.tag} ring" aria-valuenow={b.r.origin} title="{b.r.device}: drag onto buttons or faders"
          onpointerdown={(e) => { if (rights.canProgram) dragRing(e, b.r, gridWidth(engine.show?.input)); }}>{b.r.tag} <span class="gr">⠿</span></span>
      {/if}
    </div>
  {/each}
</div>
{/if}
</div>

<style>
  .pbw { height: 100%; min-height: 0; }
  .kcol { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .krow { flex: none; display: flex; }
  .bank { flex: none; display: grid; gap: 2px; align-content: start; padding-left: 4px; border-left: 1px solid #2a2a2a; }
  .bk { height: 58px; display: flex; }
  .extras { flex: none; width: 100px; display: flex; flex-direction: column; gap: 2px; overflow: auto; padding-left: 4px; border-left: 1px solid #2a2a2a; }
  .ex { flex: none; height: 34px; display: flex; flex-direction: column; align-items: flex-start; justify-content: center; text-align: left; padding: 0 6px;
    background: #1b1b1b; border: 1px solid var(--tile-line); border-radius: 2px; color: #ddd; overflow: hidden; }
  .ex:disabled { opacity: 1; background: #151515; color: #aaa; cursor: default; }
  .en { font-size: 8px; color: var(--dim); white-space: nowrap; }
  .ef { font-size: 11px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 100%; }
  .strips { height: 100%; display: flex; gap: 2px; padding: 3px; position: relative; overflow: hidden; }
  .ring { position: absolute; top: 1px; bottom: 1px; border: 2px solid var(--rc); border-radius: 3px; pointer-events: none; box-sizing: border-box; }
  .ring.idle { border-style: dashed; }
  .ring.drag { box-shadow: 0 0 0 1px var(--rc), 0 0 12px color-mix(in srgb, var(--rc) 45%, transparent); }
  .tag { position: absolute; top: -1px; right: -1px; padding: 0 4px; font: 700 9px/13px 'JetBrains Mono', ui-monospace, monospace; color: #111; background: var(--rc);
    border-radius: 0 2px 0 2px; white-space: nowrap; pointer-events: auto; cursor: grab; touch-action: none; }
  .tag::before { content: ''; position: absolute; inset: -8px 0 -10px -12px; }
  .gr { opacity: .7; }
  .shift { display: grid; grid-template-columns: 1fr 1fr; gap: 2px; }
  .shift .tile { height: 34px; }
  .shift .tile:disabled { opacity: .3; }
  .rng { font-size: 9px; text-align: center; }
  .gm { flex: none; display: flex; flex-direction: column; gap: 2px; }
  .gm .lcd { height: 62px; padding: 4px 6px; background: #202020; border: 1px solid #333; display: flex; flex-direction: column; }
  .bo { height: 46px; color: var(--warn); border-color: #4a2626; }
  .short .bo { height: 30px; }
  .short .shift .tile { height: 28px; }
  .gml { font-size: 10px; text-align: center; }
  .bo.on { background: #4a1818; color: #fff; }
</style>
