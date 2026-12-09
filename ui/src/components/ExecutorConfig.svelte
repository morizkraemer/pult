<script lang="ts">
  // Settings of the selected executor: what it holds, fader function, and
  // what each key does. Changes are show edits, so Oops undoes them.
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { execKeys, execName, isButton, KEY_FUNCTIONS, keyLabel } from '../lib/executors';
  import type { FaderFunction, KeyFunction, Priority } from '../lib/types';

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
  const FADERS: { id: FaderFunction; label: string; help: string }[] = [
    { id: 'master', label: 'Master', help: 'intensity of the sequence' },
    { id: 'temp', label: 'Temp', help: 'on while up' },
    { id: 'crossfade', label: 'X-Fade', help: 'moving it end to end is a Go; the fader is the fade' },
    { id: 'rate', label: 'Rate', help: 'fade speed of this sequence, 50% = normal' },
  ];
  const seqId = $derived(e && typeof e.assignment === 'object' && 'sequence' in e.assignment ? e.assignment.sequence : null);
  const seq = $derived(seqId != null ? show?.sequences.find((s) => s.id === seqId) ?? null : null);
  const PRIORITIES: Priority[] = ['lowest', 'low', 'normal', 'high', 'highest'];
  function seqOption(field: string, value: unknown) {
    if (seq) send({ cmd: 'edit', op: 'update_sequence', id: seq.id, [field]: value });
  }
  const bpm = $derived(e ? engine.snap?.state.speed_bpm?.[String(e.id)] ?? null : null);
  let bpmText = $state('');
</script>

<div class="body">
    <div class="head">{e ? `${e.page}.${e.slot} ${show ? execName(show, e) : ''}` : 'No executor selected'}</div>
    {#if !e}
      <p class="dim">Tap an executor's label to select it. Then set its keys and fader here, or type Assign Sequence 3 At Executor 1.4.</p>
    {:else}
      {#if seq && isButton(e)}
        <div class="lbl dim">Button executor: one key, no fader</div>
      {/if}
      {#if seq && !isButton(e)}
        <div class="lbl dim">Fader</div>
        <div class="row">
          {#each FADERS as f}<button type="button" class="tile c" class:sel={e.fader === f.id} title={f.help} onclick={() => setFader(f.id)}>{f.label}</button>{/each}
        </div>
      {/if}
      {#if seq}
        <div class="lbl dim">Priority</div>
        <div class="row">
          {#each PRIORITIES as p}<button type="button" class="tile c" class:sel={(seq.priority ?? 'normal') === p} onclick={() => seqOption('priority', p)}>{p[0].toUpperCase() + p.slice(1)}</button>{/each}
        </div>
        <div class="row">
          <button type="button" class="tile c" class:sel={!!seq.mib} title="dark fixtures move to the next cue's look before they fade up" onclick={() => seqOption('mib', !seq.mib)}>Move in black {seq.mib ? 'on' : 'off'}</button>
        </div>
      {:else if e.assignment === 'fx_speed'}
        <div class="lbl dim">Speed master: {bpm ? `${Math.round(bpm)} BPM drives its phasers` : 'scales phaser speed (no BPM set)'}</div>
        <div class="row">
          <button type="button" class="tile c" onclick={() => send({ cmd: 'learn', executor: e.id })}>Learn (tap)</button>
          <input class="bpm m" inputmode="decimal" placeholder="BPM" bind:value={bpmText} data-calc-title="Speed master BPM" min="0" data-calc-unit="BPM"
            onchange={() => { if (Number(bpmText) > 0) { send({ cmd: 'speed_bpm', executor: e.id, bpm: Number(bpmText) }); bpmText = ''; } }}
            onkeydown={(ev) => { if (ev.key === 'Enter' && Number(bpmText) > 0) { send({ cmd: 'speed_bpm', executor: e.id, bpm: Number(bpmText) }); bpmText = ''; } }} />
          <button type="button" class="tile c" disabled={!bpm} onclick={() => send({ cmd: 'speed_bpm', executor: e.id, bpm: null })}>Clear BPM</button>
        </div>
      {/if}
      <div class="lbl dim">{isButton(e) ? 'Key' : 'Keys'} {#if !isButton(e)}<span class="cnt">
        {#each [1, 2, 3, 4] as n}<button type="button" class="mini" class:on={keys.length === n} onclick={() => keyCount(n)}>{n}</button>{/each}
      </span>{/if}</div>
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

<style>
  .head { color: #d6d6d6; font-weight: 600; font-size: 11px; }
  .body { min-height: 100%; padding: 8px; display: flex; flex-direction: column; gap: 6px; }
  .lbl { font-size: 11px; display: flex; align-items: center; gap: 8px; }
  .row { display: flex; gap: 2px; }
  .row .tile { flex: 1; height: 44px; }
  .fns { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 2px; }
  .fns .tile { height: 44px; }
  .fns .n { font-family: inherit; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .mini { height: var(--chip-h); width: calc(var(--chip-h) + 6px); border: 1px solid var(--tile-line); background: var(--tile); border-radius: 2px; font-size: 10px; color: #a8a8a8; padding: 0; }
  .mini.on { border-color: var(--sel-line); color: var(--sel); background: var(--sel-bg); }
  .foot { margin-top: auto; }
  .bpm { flex: 1; min-width: 0; height: 44px; background: var(--tile); border: 1px solid var(--tile-line); color: var(--bright); text-align: center; border-radius: 2px; }
  p { margin: 4px; line-height: 1.5; }
</style>
