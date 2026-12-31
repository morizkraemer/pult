<script lang="ts">
  // The computers and tablets that open Pult here: name and rights. The engine remembers
  // them (station.json), so they hold in every show and when a device comes back. Which
  // screens a device opens is decided on the device itself.
  import '../center.css';
  import Icon from '../components/Icon.svelte';
  import { engine } from '../lib/engine.svelte';
  import { deviceId, rights, RIGHTS } from '../lib/rights.svelte';
  import { scrollbar } from '../lib/scrollbar';
  import type { KnownDevice, Rights } from '../lib/types';
  import { when } from '../lib/when';

  let list = $state<KnownDevice[]>([]);
  let error = $state('');
  let id = $state<string | null>(null);
  const d = $derived(list.find((x) => x.id === id));
  $effect(() => {
    if (!engine.connected) return;
    const load = () => engine.send({ cmd: 'list_devices' }).then((l) => (list = l)).catch(() => {});
    load();
    const t = setInterval(load, 2000);
    return () => clearInterval(t);
  });
  async function send(cmd: 'set_device' | 'forget_device', patch: { name?: string; rights?: Rights } = {}) {
    try { list = await engine.send({ cmd, device: id, ...patch }); error = ''; return true; }
    catch (e) { error = (e as Error).message; return false; }
  }
  const nameOf = (x: KnownDevice) => x.name || x.kind;
  const may = (x: KnownDevice) => RIGHTS.find((r) => r.id === (x.local ? 'full' : x.rights))!.name;
  const on = $derived(list.filter((x) => x.online).length);
  const screensOf = (x: KnownDevice) => (x.screens.length ? `Screen ${x.screens.join(', ')}` : '');
</script>

<div class="midpage">
  <div class="mid">
    {#if d}
      <header><button type="button" class="k back" onclick={() => { id = null; error = ''; }}><Icon n="left" /><span>Back</span></button><h3>{nameOf(d)}</h3></header>
      <div class="cells">
        <label class="f half"><span class="n">Name</span><input value={d.name} placeholder={d.kind} maxlength="40" autocomplete="off" spellcheck="false" disabled={!rights.full} onchange={(e) => send('set_device', { name: e.currentTarget.value })} /></label>
        <div class="f half"><span class="n">{d.online ? screensOf(d) || 'Connected' : 'Last seen'}</span><span class="v" class:ok={d.online}>{d.online ? d.addr : when(d.seen)}</span></div>
      </div>
      <h4>What it may do</h4>
      <div class="list">
        {#each RIGHTS as x (x.id)}
          {@const lit = x.id === (d.local ? 'full' : d.rights)}
          <button type="button" class="rg" class:pick={lit} aria-pressed={lit} disabled={!rights.full || d.local} onclick={() => send('set_device', { rights: x.id })}><b>{x.name}</b><span>{x.info}</span></button>
        {/each}
      </div>
      <div class="state">{#if error}<span class="err">{error}</span>{:else if d.local}The computer the engine runs on may always do everything{:else if !rights.full}Only a device with Full can change this{:else}Counts for every screen it opens, in every show{/if}</div>
      <div class="keys"><button type="button" class="k" disabled={d.online || !rights.full} onclick={async () => { if (await send('forget_device')) id = null; }}><Icon n="trash" /><span>{d.online ? 'Forget (when it is off)' : 'Forget this device'}</span></button></div>
    {:else}
      <section class="now"><div class="nm">{on} device{on === 1 ? '' : 's'} connected</div><div class="state">Computers and tablets that have Pult open. Tap one to name it or limit it</div></section>
      <div class="list" use:scrollbar>
        {#each list as x (x.id)}
          <button type="button" class="r" class:off={!x.online} onclick={() => (id = x.id)}>
            <span class="who"><b>{nameOf(x)}</b><small>{[x.id === deviceId ? 'This device' : '', x.name && x.kind, screensOf(x)].filter(Boolean).join(', ')}</small></span>
            <span class="con">{x.online ? 'Connected' : when(x.seen)}</span><span class="sf" class:lim={may(x) !== 'Full'}>{may(x)}</span><Icon n="right" />
          </button>
        {/each}
      </div>
    {/if}
  </div>
</div>

<style>
  .f .v { font-size: 18px; line-height: 1.2; font-weight: 700; color: #a8a8a8; } .f .v.ok { color: #8fd69a; }
  .r, .rg { width: 100%; min-height: 60px; display: grid; grid-template-columns: minmax(0, 1fr) 140px 110px auto; align-items: center; gap: 12px; padding: 0 16px; border: 0; border-bottom: 1px solid #232323; border-radius: 0; background: none; text-align: left; font: inherit; font-size: 15px; color: #c4c4c4; }
  .who { min-width: 0; display: flex; flex-direction: column; gap: 2px; } .who > * { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  b { font-size: 16px; font-weight: 600; color: #eee; } small { font-size: 13px; color: #8a8a8a; }
  .con { color: #8fd69a; } .off .con, .off b { color: #7a7a7a; } .lim { color: var(--sel); }
  .rg { grid-template-columns: 110px minmax(0, 1fr); padding: 10px 16px; line-height: 1.35; } .rg span::first-letter { text-transform: uppercase; }
  .rg.pick { background: #4a3e14; } .rg.pick, .rg.pick b { color: var(--sel); } .rg:disabled:not(.pick), .rg:disabled:not(.pick) b { color: #6f6f6f; }
  .list + .state { margin: 4px 16px 12px; }
</style>
