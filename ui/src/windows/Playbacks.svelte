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
  import PlaybackLabels from './PlaybackLabels.svelte';
  import { execView } from '../lib/executors';
  import type { WindowSettings } from '../lib/layout';

  let { settings = {} }: { settings?: WindowSettings } = $props();
  // PROTOTYPE strip model: the console's strip (built in Menu > Console
  // builder, here presets) sets each column's shape: knobs, keys, fader.
  // Knob option 'fn': the knob is a second function of the column's
  // executor; 'own': the knob is its own executor (MA3 301/401 style).
  const STRIPS: Record<string, { cols: number; knobs: number; keys: number }> = {
    pult: { cols: 10, knobs: 0, keys: 3 }, f1: { cols: 4, knobs: 1, keys: 1 }, xtouch: { cols: 8, knobs: 1, keys: 2 },
    nano: { cols: 8, knobs: 1, keys: 3 }, lcxl: { cols: 8, knobs: 3, keys: 2 } };
  const strip = $derived(STRIPS[String(settings.strip ?? 'pult')] ?? STRIPS.pult);
  const knobMode = $derived(settings.knobMode === 'own' ? 'own' : 'fn');
  const knobLook = $derived(strip.knobs ? 'dial' : null);
  const knobRowsWanted = $derived(strip.knobs);
  const SECOND = [
    { fn: 'SPEED', value: 0.5, text: (v: number) => `x${(v * 2).toFixed(2)}` },
    { fn: 'RATE', value: 0.5, text: (v: number) => `x${(v * 2).toFixed(2)}` },
    { fn: 'X-FADE', value: 0, text: (v: number) => `${Math.round(v * 100)}%` },
  ];

  const snap = $derived(engine.snap);
  const page = $derived(snap?.state.page ?? 1);
  const execs = $derived(engine.show ? pageExecutors(engine.show, snap, page, strip.cols).slice(0, strip.knobs || strip.cols !== 10 ? strip.cols : undefined) : []);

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
  const avail = $derived(Math.max(0, W - gmW - 8));
  const fit = $derived(Math.max(1, Math.min(execs.length, Math.floor((avail + 2) / 46))));
  let first = $state(0);
  const start = $derived(Math.min(first, Math.max(0, execs.length - fit)));
  const shown = $derived(execs.slice(start, start + fit));
  const per = $derived(shown.length ? (avail - 2 * (shown.length - 1)) / shown.length : 0);
  // Knob rows: dials 64-120 px, tiles 50-62 px; fewer rows when short.
  const knobH = $derived(Math.max(64, Math.min(knobMode === 'fn' ? 96 : 124, (H - 250) / Math.max(1, knobRowsWanted))));
  const knobRows = $derived(!knobLook ? 0 : Math.max(0, Math.min(knobRowsWanted, Math.floor((H - 200) / knobH))));
  const knobSize = $derived(per < 70 ? 'S' : per < 110 ? 'M' : 'L');
  const keysShown = $derived(per >= 160 ? 4 : per >= 120 ? 3 : per >= 84 ? 2 : per >= 48 ? 1 : 0);

  // Controller rings on the faders (dragged here from a Button executors
  // window): a box around the executors their pads and faders play.
  const ringsF = $derived(rings(engine.show).filter((r) => r.area === 'faders'));
  // Keep the first ring in view (◀ ▶ shift), not while it is dragged.
  $effect(() => {
    const r = ringsF[0];
    if (!r || ringDrag.active || fit >= execs.length) return;
    const i = r.origin - 1, last = Math.min(execs.length, i + r.cols) - 1;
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

{#if settings.display === 'labels'}
  <PlaybackLabels {strip} knobFns={knobMode === 'fn' ? SECOND.map((x) => x.fn) : []} />
{:else}
<div class="strips" bind:this={stripsEl} bind:clientWidth={W} bind:clientHeight={H}>
  {#each shown as x (x.slot)}
    {#if knobRows && engine.show}
      <div class="kcol">
        {#each [300, 400, 500].slice(0, knobRows) as row, i}
          <div class="krow" style="height:{knobH}px">
            {#if knobMode === 'fn'}<KnobExec {x} {page} look="dial" size={knobSize} second={SECOND[i]} />
            {:else}<KnobExec x={execView(engine.show, snap, page, row + x.slot)} {page} look="dial" size={knobSize} />{/if}
          </div>
        {/each}
        <ExecutorStrip {x} {page} keysShown={Math.min(keysShown, strip.keys)} />
      </div>
    {:else}<ExecutorStrip {x} {page} keysShown={Math.min(keysShown, strip.keys)} />{/if}
  {/each}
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

<style>
  .kcol { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .krow { flex: none; display: flex; }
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
