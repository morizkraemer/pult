<script lang="ts">
  // Settings of the selected executor: what it holds, fader function, and
  // what each key does. Changes are show edits, so Oops undoes them.
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { execKeys, execName, isButton, KEY_FUNCTIONS, keyLabel, speedMasterOf, speedMasterText } from '../lib/executors';
  import type { Assignment, FaderFunction, KeyFunction, Priority } from '../lib/types';
  import SpeedMasterPick from './SpeedMasterPick.svelte';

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
    { id: 'speed', label: 'Speed', help: 'phaser speed of this sequence, 50% = normal (when Speed master is None)' },
  ];
  // Which MA3 "Select … Master" grid is open: the sequence's Speed or Rate
  // master, or the master this executor is assigned to.
  let picking = $state<'speed' | 'rate' | 'assign' | 'exclusive' | null>(null);
  $effect(() => { void ui.selectedExecutor; picking = null; });
  const sm = $derived(speedMasterOf(e?.assignment));
  function assign(a: Assignment) {
    if (!e) return;
    picking = null;
    send({ cmd: 'edit', op: 'assign', page: e.page, slot: e.slot, assignment: a, fader: 'master' });
  }
  const seqId = $derived(e && typeof e.assignment === 'object' && 'sequence' in e.assignment ? e.assignment.sequence : null);
  const seq = $derived(seqId != null ? show?.sequences.find((s) => s.id === seqId) ?? null : null);
  const PRIORITIES: Priority[] = ['lowest', 'low', 'normal', 'high', 'highest'];
  function seqOption(field: string, value: unknown) {
    if (seq) send({ cmd: 'edit', op: 'update_sequence', id: seq.id, [field]: value });
  }
  // Exclusive groups: a Go on one sequence turns the others in its group off.
  const GROUPS = Array.from({ length: 16 }, (_, i) => i + 1);
  const members = (n: number) => (show?.sequences ?? []).filter((s) => s.exclusive_group === n);
  const others = $derived(seq?.exclusive_group ? members(seq.exclusive_group).filter((s) => s.id !== seq.id) : []);
  const bpm = $derived(sm != null ? engine.snap?.state.speed_bpm?.[String(sm)] ?? null : null);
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
        <div class="lbl dim">Exclusive group</div>
        <div class="row">
          <button type="button" class="tile" class:sel={picking === 'exclusive'} aria-expanded={picking === 'exclusive'} title="a Go, Toggle or Flash here turns the other sequences in the group off, with their own off fade" onclick={() => (picking = picking === 'exclusive' ? null : 'exclusive')}>
            <span class="n">{seq.exclusive_group ? `Group ${seq.exclusive_group}` : 'None'}</span>
            <span class="l">{!seq.exclusive_group ? 'runs alongside anything' : others.length ? `turns off ${others.map((s) => s.name || `Sequence ${s.id}`).join(', ')}` : 'no other sequence in it yet'}</span>
          </button>
        </div>
        {#if picking === 'exclusive'}
          <div class="pick" role="listbox" aria-label="Exclusive group">
            <button type="button" role="option" class="tile" class:sel={!seq.exclusive_group} aria-selected={!seq.exclusive_group} onclick={() => { seqOption('exclusive_group', 0); picking = null; }}>
              <span class="l">None</span><span class="n">no group</span>
            </button>
            {#each GROUPS as n}
              {@const m = members(n).filter((s) => s.id !== seq.id)}
              <button type="button" role="option" class="tile" class:sel={seq.exclusive_group === n} class:idle={!m.length} aria-selected={seq.exclusive_group === n} onclick={() => { seqOption('exclusive_group', n); picking = null; }}>
                <span class="l">Group {n}</span><span class="n">{m.length ? m.map((s) => s.name || `Seq ${s.id}`).join(', ') : 'empty'}</span>
              </button>
            {/each}
          </div>
        {/if}
      {:else if sm != null}
        <div class="lbl dim">Speed master 3.{sm} · {speedMasterText(engine.snap, sm)}{bpm ? ` (${Math.round(bpm)} BPM at 50%)` : ''}</div>
        <div class="row">
          <button type="button" class="tile c" onclick={() => send({ cmd: 'learn', master: sm })}>Learn (tap)</button>
          <input class="bpm m" inputmode="decimal" placeholder="BPM" bind:value={bpmText} data-calc-title="Speed master 3.{sm} BPM" min="0" data-calc-unit="BPM"
            onchange={() => { if (Number(bpmText) > 0) { send({ cmd: 'speed_bpm', master: sm, bpm: Number(bpmText) }); bpmText = ''; } }}
            onkeydown={(ev) => { if (ev.key === 'Enter' && Number(bpmText) > 0) { send({ cmd: 'speed_bpm', master: sm, bpm: Number(bpmText) }); bpmText = ''; } }} />
          <button type="button" class="tile c" disabled={!bpm} onclick={() => send({ cmd: 'speed_bpm', master: sm, bpm: null })}>Clear BPM</button>
        </div>
      {/if}
      {#if seq}
        <div class="lbl dim">Sequence {seq.id} speed (MA3 Sequence Settings)</div>
        <div class="row">
          <button type="button" class="tile" class:sel={picking === 'speed'} aria-expanded={picking === 'speed'} onclick={() => (picking = picking === 'speed' ? null : 'speed')}>
            <span class="n">Speed master</span><span class="l">{seq.speed_master ? `Speed 3.${seq.speed_master} · ${speedMasterText(engine.snap, seq.speed_master)}` : 'None · own Speed fader'}</span>
          </button>
          <button type="button" class="tile" class:sel={picking === 'rate'} aria-expanded={picking === 'rate'} onclick={() => (picking = picking === 'rate' ? null : 'rate')}>
            <span class="n">Rate master</span><span class="l">{seq.rate_master ? `Speed 3.${seq.rate_master} · ${speedMasterText(engine.snap, seq.rate_master)}` : 'None · own Rate fader'}</span>
          </button>
        </div>
        {#if picking === 'speed' || picking === 'rate'}
          {@const which = picking}
          <SpeedMasterPick value={which === 'speed' ? seq.speed_master : seq.rate_master}
            none={which === 'speed' ? 'own Speed fader' : 'own Rate fader'}
            onPick={(n) => { seqOption(which === 'speed' ? 'speed_master' : 'rate_master', n ?? 0); picking = null; }} />
        {/if}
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
      {#if picking === 'assign'}
        <div class="lbl dim">Assign Master 3.x At Executor {e.page}.{e.slot}</div>
        <SpeedMasterPick value={sm} none="keep what it holds" onPick={(n) => (n == null ? (picking = null) : assign({ speed_master: n }))} />
      {/if}
      <div class="row foot">
        <button type="button" class="tile c" class:sel={picking === 'assign'} aria-expanded={picking === 'assign'} onclick={() => (picking = picking === 'assign' ? null : 'assign')}>{sm != null ? 'Other speed master' : 'Assign speed master'}</button>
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
  .pick { display: grid; grid-template-columns: repeat(auto-fill, minmax(104px, 1fr)); gap: 2px; }
  .pick .tile { height: 44px; }
  .pick .n { font-family: inherit; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; font-size: 10px; }
  .pick .idle .l { color: #8a8a8a; }
  .bpm { flex: 1; min-width: 0; height: 44px; background: var(--tile); border: 1px solid var(--tile-line); color: var(--bright); text-align: center; border-radius: 2px; }
  p { margin: 4px; line-height: 1.5; }
</style>
