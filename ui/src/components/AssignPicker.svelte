<script lang="ts">
  // Assign to an empty executor (Setup mode, tap an empty slot): pick a
  // sequence, a master, a group master or a speed master. Same lists as
  // Executor settings > Holds. Picking assigns and closes.
  import { engine } from '../lib/engine.svelte';
  import type { Assignment } from '../lib/types';
  import SpeedMasterPick from './SpeedMasterPick.svelte';

  let { page, slot, onDone }: { page: number; slot: number; onDone: () => void } = $props();
  const show = $derived(engine.show);
  const hasRate = $derived((show?.executors ?? []).some((x) => x.assignment === 'rate_master'));
  let err = $state('');
  async function assign(a: Assignment) {
    err = '';
    try { await engine.send({ cmd: 'edit', op: 'assign', page, slot, assignment: a, fader: 'master' } as never); onDone(); }
    catch (x) { err = (x as Error).message; }
  }
</script>

<div class="ap">
  {#if err}<div class="err">{err}</div>{/if}
  <div class="sh">Sequences</div>
  <div class="list">
    {#each show?.sequences ?? [] as s}
      <button type="button" class="tile" onclick={() => assign({ sequence: s.id })}><span class="l">{s.id} {s.name}</span><span class="n">{s.cues.length} {s.cues.length === 1 ? 'cue' : 'cues'}</span></button>
    {:else}
      <span class="dim">No sequences yet. Store a cue first.</span>
    {/each}
  </div>
  <div class="sh">Masters</div>
  <div class="list">
    <button type="button" class="tile" onclick={() => assign('grand_master')}><span class="l">Grand master</span><span class="n">everything on stage</span></button>
    <button type="button" class="tile" disabled={hasRate} onclick={() => assign('rate_master')}><span class="l">Rate master</span><span class="n">{hasRate ? 'already on another executor' : 'every cue fade and wait'}</span></button>
  </div>
  {#if show?.groups?.length}
    <div class="sh">Group masters</div>
    <div class="list">
      {#each show.groups as g}
        <button type="button" class="tile" onclick={() => assign({ group_master: g.id })}><span class="l">{g.id} {g.name}</span><span class="n">{g.fixtures.length} fixtures</span></button>
      {/each}
    </div>
  {/if}
  <div class="sh">Speed masters</div>
  <SpeedMasterPick value={undefined} none="leave it empty" onPick={(n) => (n == null ? onDone() : assign({ speed_master: n }))} />
</div>

<style>
  .ap { display: flex; flex-direction: column; gap: 6px; padding: 10px 12px; }
  .sh { font-size: 10px; letter-spacing: .08em; text-transform: uppercase; color: #8f8f8f; font-weight: 700; padding-bottom: 3px; border-bottom: 1px solid #2a2a2a; margin-top: 4px; }
  .list { display: grid; grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); gap: 2px; }
  .list .tile { height: 44px; }
  .list .n { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; font-size: 10px; }
  .err { color: var(--warn); font-size: 12px; }
  .dim { font-size: 11px; }
</style>
