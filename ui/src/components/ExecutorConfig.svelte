<script lang="ts">
  // Settings of the selected executor: what it holds, fader function, and
  // what each key does. Changes are show edits, so Oops undoes them.
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { execKeys, execName, KEY_FUNCTIONS, keyLabel } from '../lib/executors';
  import type { FaderFunction, KeyFunction } from '../lib/types';

  const show = $derived(engine.show);
  const e = $derived(show?.executors.find((x) => x.id === ui.selectedExecutor) ?? null);
  const keys = $derived(execKeys(e));
  let editing = $state<number | null>(null);
  let err = $state('');

  async function send(cmd: Record<string, unknown>) {
    err = '';
    try { await engine.send(cmd as never); } catch (x) { err = (x as Error).message; }
  }
  function setKey(i: number, k: KeyFunction) {
    if (!e) return;
    const next = [...keys];
    next[i] = k;
    editing = null;
    send({ cmd: 'edit', op: 'executor_keys', page: e.page, slot: e.slot, keys: next });
  }
  function keyCount(n: number) {
    if (!e) return;
    const next = [...keys];
    while (next.length < n) next.push('empty');
    next.length = n;
    send({ cmd: 'edit', op: 'executor_keys', page: e.page, slot: e.slot, keys: next });
  }
  function setFader(f: FaderFunction) {
    if (!e) return;
    send({ cmd: 'edit', op: 'assign', page: e.page, slot: e.slot, assignment: e.assignment, fader: f, keys });
  }
  const FADERS: { id: FaderFunction; label: string }[] = [{ id: 'master', label: 'Master' }, { id: 'temp', label: 'Temp' }];
</script>

<section class="win cfg" aria-label="Executor settings">
  <div class="wt"><b>Executor</b><span>{e ? `${e.page}.${e.slot} ${show ? execName(show, e) : ''}` : 'none selected'}</span></div>
  <div class="wb body">
    {#if !e}
      <p class="dim">Tap an executor's label to select it. Then set its keys and fader here, or type Assign Sequence 3 At Executor 1.4.</p>
    {:else}
      <div class="lbl dim">Fader</div>
      <div class="row">
        {#each FADERS as f}<button type="button" class="tile c" class:sel={e.fader === f.id} onclick={() => setFader(f.id)}>{f.label}</button>{/each}
      </div>
      <div class="lbl dim">Keys <span class="cnt">
        {#each [1, 2, 3, 4] as n}<button type="button" class="mini" class:on={keys.length === n} onclick={() => keyCount(n)}>{n}</button>{/each}
      </span></div>
      <div class="row">
        {#each keys as k, i}
          <button type="button" class="tile" class:sel={editing === i} onclick={() => (editing = editing === i ? null : i)}>
            <span class="n">Key {i + 1}</span><span class="l">{keyLabel(k) || 'empty'}</span>
          </button>
        {/each}
      </div>
      {#if editing !== null}
        <div class="lbl dim">Key {editing + 1} does</div>
        <div class="fns">
          {#each KEY_FUNCTIONS as f}
            <button type="button" class="tile" class:sel={keys[editing] === f.id} onclick={() => setKey(editing!, f.id)}>
              <span class="l">{f.label || 'Empty'}</span><span class="n">{f.help}</span>
            </button>
          {/each}
        </div>
      {/if}
      <div class="row foot">
        <button type="button" class="tile c" onclick={() => send({ cmd: 'edit', op: 'clear_slot', page: e.page, slot: e.slot }).then(() => (ui.selectedExecutor = null))}>Clear slot</button>
      </div>
      {#if err}<p class="err">{err}</p>{/if}
    {/if}
  </div>
</section>

<style>
  .cfg { width: 330px; flex: none; }
  .body { padding: 8px; display: flex; flex-direction: column; gap: 6px; }
  .lbl { font-size: 11px; display: flex; align-items: center; gap: 8px; }
  .row { display: flex; gap: 2px; }
  .row .tile { flex: 1; height: 44px; }
  .fns { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 2px; }
  .fns .tile { height: 44px; }
  .fns .n { font-family: inherit; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .mini { height: var(--chip-h); width: calc(var(--chip-h) + 6px); border: 1px solid var(--tile-line); background: var(--tile); border-radius: 2px; font-size: 10px; color: #a8a8a8; padding: 0; }
  .mini.on { border-color: var(--sel); color: var(--sel); }
  .foot { margin-top: auto; }
  p { margin: 4px; line-height: 1.5; }
</style>
