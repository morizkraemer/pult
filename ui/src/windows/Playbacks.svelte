<script lang="ts">
  // The executors of the current page with faders, and the grand master.
  import { engine } from '../lib/engine.svelte';
  import { pageExecutors } from '../lib/executors';
  import ExecutorStrip from '../components/ExecutorStrip.svelte';
  import Fader from '../components/Fader.svelte';

  const snap = $derived(engine.snap);
  const page = $derived(snap?.state.page ?? 1);
  const execs = $derived(engine.show ? pageExecutors(engine.show, snap, page, 10) : []);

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
  const keysShown = $derived(per >= 160 ? 4 : per >= 120 ? 3 : per >= 84 ? 2 : per >= 48 ? 1 : 0);
</script>

<div class="strips" bind:clientWidth={W} bind:clientHeight={H}>
  {#each shown as x (x.slot)}<ExecutorStrip {x} {page} {keysShown} />{/each}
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
</div>

<style>
  .strips { height: 100%; display: flex; gap: 2px; padding: 3px; }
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
