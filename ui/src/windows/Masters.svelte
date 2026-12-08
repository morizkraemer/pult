<script lang="ts">
  // Every master in the show, whatever page it sits on: grand master, rate
  // masters, speed masters (with Learn and BPM) and group masters. Masters
  // without an executor yet can be created from here on a free slot.
  import { engine } from '../lib/engine.svelte';
  import { execName, masterInfo } from '../lib/executors';
  import type { Assignment, Executor } from '../lib/types';
  import Fader from '../components/Fader.svelte';

  const show = $derived(engine.show);
  const snap = $derived(engine.snap);
  const masters = $derived(
    (show?.executors ?? []).filter((e) => e.assignment === 'grand_master' || e.assignment === 'rate_master' || e.assignment === 'fx_speed'
      || (typeof e.assignment === 'object' && 'group_master' in e.assignment))
      .sort((a, b) => order(a) - order(b) || a.page - b.page || a.slot - b.slot),
  );
  function order(e: Executor) {
    return e.assignment === 'grand_master' ? 0 : e.assignment === 'rate_master' ? 1 : e.assignment === 'fx_speed' ? 2 : 3;
  }
  function level(e: Executor) {
    if (e.assignment === 'grand_master') return snap?.state.grand_master ?? 1;
    const half = e.assignment === 'fx_speed' || e.assignment === 'rate_master';
    return snap?.state.faders[String(e.id)] ?? (half ? 0.5 : 1);
  }
  function set(e: Executor, v: number) {
    if (e.assignment === 'grand_master') engine.fire({ cmd: 'grand_master', value: v });
    else engine.fire({ cmd: 'fader', executor: e.id, value: v });
  }
  let err = $state('');
  // Put a new master on the first free slot of page 1 from slot 11 up.
  function add(assignment: Assignment) {
    if (!show) return;
    let slot = 11;
    while (show.executors.some((e) => e.page === 1 && e.slot === slot)) slot++;
    err = '';
    engine.send({ cmd: 'edit', op: 'assign', page: 1, slot, assignment }).catch((x) => (err = (x as Error).message));
  }
  // Small window (board 15C): strips share the width, the add buttons fold into "+".
  let W = $state(0);
  const narrow = $derived(W > 0 && W < 300);
  let adding = $state(false);
  const hasRate = $derived((show?.executors ?? []).some((e) => e.assignment === 'rate_master'));
</script>

<div class="body" bind:clientWidth={W}>
  <div class="strips">
    {#each masters as e (e.id)}
      {@const v = level(e)}
      <div class="strip">
        <div class="lcd">
          <span class="m dim" style="font-size:9px">{e.page}.{e.slot}</span>
          <span class="nm">{show ? execName(show, e) : ''}</span>
          <span class="m info">{e.assignment === 'grand_master' ? `${Math.round(v * 100)}%` : masterInfo(e, snap, v)}</span>
        </div>
        {#if e.assignment === 'fx_speed'}
          <button type="button" class="tile c learn" onclick={() => engine.send({ cmd: 'learn', executor: e.id })}>Learn</button>
        {:else if e.assignment === 'rate_master'}
          <button type="button" class="tile c learn" onclick={() => set(e, 0.5)}>Normal</button>
        {:else}
          <button type="button" class="tile c learn" onclick={() => set(e, 1)}>Full</button>
        {/if}
        <Fader value={v} onChange={(x) => set(e, x)} label="{show ? execName(show, e) : ''} fader" />
      </div>
    {/each}
    {#if masters.length === 0}<p class="dim">No masters yet.</p>{/if}
  </div>
  <div class="add">
    {#if narrow}<button type="button" class="tile c" class:sel={adding} aria-expanded={adding} aria-label="Add a master" onclick={() => (adding = !adding)}>+</button>{/if}
    {#if !narrow || adding}
    {#if !hasRate}<button type="button" class="tile c" onclick={() => add('rate_master')}>+ Rate master</button>{/if}
    <button type="button" class="tile c" onclick={() => add('fx_speed')}>+ Speed master</button>
    {/if}
    {#if err}<span class="err">{err}</span>{/if}
  </div>
</div>

<style>
  .body { height: 100%; display: flex; flex-direction: column; padding: 3px; gap: 3px; }
  .strips { flex: 1; min-height: 0; display: flex; gap: 2px; overflow-x: auto; }
  .strip { flex: 1 1 0; min-width: 56px; max-width: 92px; display: flex; flex-direction: column; gap: 2px; }
  .lcd { height: 62px; padding: 4px 6px; background: #202020; border: 1px solid #333; display: flex; flex-direction: column; overflow: hidden; }
  .nm { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .info { font-size: 10px; color: var(--sel); white-space: nowrap; }
  .learn { height: 40px; }
  .add { display: flex; gap: 2px; align-items: center; }
  .add .tile { height: 32px; padding: 0 10px; flex: 0 1 auto; min-width: 0; }
  p { margin: 8px; }
</style>
