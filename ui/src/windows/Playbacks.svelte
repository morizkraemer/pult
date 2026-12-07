<script lang="ts">
  // The executors of the current page with faders, and the grand master.
  import { engine } from '../lib/engine.svelte';
  import { pageExecutors } from '../lib/executors';
  import ExecutorStrip from '../components/ExecutorStrip.svelte';
  import Fader from '../components/Fader.svelte';

  const snap = $derived(engine.snap);
  const page = $derived(snap?.state.page ?? 1);
  const execs = $derived(engine.show ? pageExecutors(engine.show, snap, page, 10) : []);
</script>

<div class="strips">
  {#each execs as x (x.slot)}<ExecutorStrip {x} {page} />{/each}
  <div class="gm">
    <button type="button" class="tile c bo" class:on={snap?.state.blackout} onclick={() => engine.fire({ cmd: 'blackout', on: !snap?.state.blackout })}>B.O.</button>
    <div class="lcd"><span class="m dim" style="font-size:9px">MASTER</span><span>Grand</span></div>
    <Fader value={snap?.state.grand_master ?? 1} onChange={(v) => engine.fire({ cmd: 'grand_master', value: v })} label="Grand master" />
  </div>
</div>

<style>
  .strips { height: 100%; display: flex; gap: 2px; padding: 3px; }
  .gm { width: 100px; flex: none; display: flex; flex-direction: column; gap: 2px; }
  .gm .lcd { height: 62px; padding: 4px 6px; background: #202020; border: 1px solid #333; display: flex; flex-direction: column; }
  .bo { height: 46px; color: var(--warn); border-color: #4a2626; }
  .bo.on { background: #4a1818; color: #fff; }
</style>
