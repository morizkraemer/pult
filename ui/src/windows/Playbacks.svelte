<script lang="ts">
  // Playbacks (canvas "Pult · Surfaces and executors"): one surface from
  // Menu > Surfaces, drawn in its shape: every executor where its
  // controls sit (a fader with its key, a knob with its key, a key). A new
  // window asks which surface first. Display Auto shows faders and dials
  // when they fit, else slim labels. The grand master sits on the right
  // when the window is wide enough.
  import { engine } from '../lib/engine.svelte';
  import { screens } from '../lib/screen.svelte';
  import { cellsContext, layoutPx } from '../lib/winSize';
  import Fader from '../components/Fader.svelte';
  import SurfaceView from '../components/SurfaceView.svelte';
  import { pickSurface, readControllers, surfaceExecs, surfaceGrid, type Controller } from '../lib/controllers';
  import { rights } from '../lib/rights.svelte';
  import type { WindowSettings } from '../lib/layout';

  let { id = '', settings = {} }: { id?: string; settings?: WindowSettings } = $props();
  const surface = $derived(pickSurface(engine.show, settings.surface ?? settings.controller));
  const list = $derived(readControllers(engine.show));
  const snap = $derived(engine.snap);

  let rawW = $state(0);
  let rawH = $state(0);
  // Layout choices follow grid cells, so they match on every screen (lib/winSize layoutPx).
  const winCells = cellsContext();
  const W = $derived(layoutPx(winCells, rawW, 0).w);
  const H = $derived(layoutPx(winCells, 0, rawH).h);
  const NEED = { fader: 170, knob: 72, key: 36 } as const;
  const g = $derived(surface ? surfaceGrid(surface) : null);
  const needs = $derived(g ? g.rowKind.reduce((n, k) => n + NEED[k], 6) : 0);
  const display = $derived(settings.display === 'labels' || settings.display === 'controls' || settings.display === 'info' ? settings.display : H > 0 && H < needs ? 'labels' : 'controls');
  const per = $derived(g && g.xs.length ? W / g.xs.length : 999);
  const gm = $derived(display === 'controls' && W >= 560 && settings.master !== false && !!g?.execs.some((e) => e.kind === 'fader'));
  const short = $derived(H > 0 && H < 300);
  const pick = (c: Controller) => { if (id) screens.setWindowSettings(id, { surface: c.id }); };
</script>

<div class="pbw" bind:clientWidth={rawW} bind:clientHeight={rawH}>
  {#if surface}
    <div class="sf"><SurfaceView {surface} {display} narrow={per < 84} tiny={per < 56} /></div>
    {#if gm}
      <div class="gm" class:short>
        <button type="button" class="tile c bo" class:on={snap?.state.blackout} onclick={() => engine.fire({ cmd: 'blackout', on: !snap?.state.blackout })}>B.O.</button>
        {#if short}<span class="m dim gml">Grand</span>{:else}<div class="lcd"><span class="m dim" style="font-size:9px">MASTER</span><span>Grand</span></div>{/if}
        <Fader value={snap?.state.grand_master ?? 1} onChange={(v) => engine.fire({ cmd: 'grand_master', value: v })} label="Grand master" />
      </div>
    {/if}
  {:else}
    <div class="pick">
      <span class="q">Which surface does this window show?</span>
      <div class="list">
        {#each list as c (c.id)}
          {@const n = surfaceExecs(c).length}
          <button type="button" class="tile sp" disabled={!id || !rights.canProgram} onclick={() => pick(c)}>
            <span class="m num">{c.number}</span><span class="nm">{c.name}</span>
            <span class="m dim">{c.touch ? 'touch' : c.device || 'no device'} · {n} executor{n === 1 ? '' : 's'} · {c.number}01–{c.number}{String(Math.max(1, n)).padStart(2, '0')}</span>
          </button>
        {:else}
          <span class="dim">No surfaces yet: build one in Menu, Surfaces.</span>
        {/each}
      </div>
    </div>
  {/if}
</div>

<style>
  .pbw { height: 100%; min-height: 0; display: flex; gap: 2px; }
  .sf { flex: 1; min-width: 0; min-height: 0; }
  .gm { flex: none; width: 84px; display: flex; flex-direction: column; gap: 2px; padding: 3px 3px 3px 0; }
  .gm .lcd { height: 62px; padding: 4px 6px; background: #202020; border: 1px solid #333; display: flex; flex-direction: column; }
  .bo { height: 46px; color: var(--warn); border-color: #4a2626; }
  .short .bo { height: 30px; }
  .gml { font-size: 10px; text-align: center; }
  .bo.on { background: #4a1818; color: #fff; }
  .pick { flex: 1; display: flex; flex-direction: column; gap: 6px; padding: 8px; overflow: auto; }
  .q { font-size: 13px; color: var(--bright); }
  .list { display: grid; grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); gap: 2px; }
  .sp { min-height: 52px; padding: 6px 10px; display: grid; grid-template-columns: auto 1fr; column-gap: 8px; align-items: center; text-align: left; }
  .sp .num { grid-row: span 2; font-size: 18px; color: var(--sel); }
  .sp .nm { font-size: 13px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sp .dim { font-size: 10px; }
</style>
