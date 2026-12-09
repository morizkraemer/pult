<script lang="ts">
  // Edits the show's output routes. Changes stay a draft until Apply, which
  // sends one set_output edit; the engine validates it and Oops undoes it.
  // Fields this editor doesn't know about are kept as they are.
  import { engine } from '../lib/engine.svelte';
  import type { ArtNetRoute, SacnRoute, Show } from '../lib/types';

  type Output = Show['output'];
  const live = $derived(engine.show?.output ?? { artnet: [], sacn: [] });
  let draft = $state<Output>({ artnet: [], sacn: [] });
  let msg = $state<{ text: string; error: boolean } | null>(null);
  const norm = (o: Output) => JSON.stringify({ ...o, artnet: o.artnet ?? [], sacn: o.sacn ?? [] });
  const dirty = $derived(norm(draft) !== norm(live));

  // Follow the engine until the operator starts editing.
  let edited = $state(false);
  $effect(() => {
    const now = norm(live);
    if (!edited) draft = JSON.parse(now);
  });

  const nextUniverse = () => Math.max(0, ...draft.artnet.map((r) => r.universe), ...(draft.sacn ?? []).map((r) => r.universe)) + 1;
  function addArtnet() {
    edited = true;
    const u = nextUniverse();
    draft.artnet.push({ universe: u, port_address: u - 1, destination: draft.artnet[0]?.destination ?? '2.255.255.255' });
  }
  function addSacn() {
    edited = true;
    const used = new Set(draft.artnet.map((r) => r.universe));
    const u = [...used].find((x) => !(draft.sacn ?? []).some((s) => s.universe === x)) ?? nextUniverse();
    (draft.sacn ??= []).push({ universe: u, sacn_universe: u, priority: 100 });
  }

  // Art-Net port address = net (7 bit) . subnet (4 bit) . universe (4 bit).
  const part = (pa: number, i: 0 | 1 | 2) => [pa >> 8, (pa >> 4) & 15, pa & 15][i];
  function setPart(r: ArtNetRoute, i: 0 | 1 | 2, v: number) {
    const p = [part(r.port_address, 0), part(r.port_address, 1), part(r.port_address, 2)];
    p[i] = Math.max(0, Math.min(i === 0 ? 127 : 15, Math.floor(v || 0)));
    r.port_address = (p[0] << 8) | (p[1] << 4) | p[2];
  }
  const setDest = (r: SacnRoute, v: string) => { const t = v.trim(); if (t) r.destination = t; else delete r.destination; };
  // `enabled` is left out of the JSON when true, so missing means on.
  const on = (x: { enabled?: boolean }) => x.enabled !== false;
  function flip(x: { enabled?: boolean }) { edited = true; if (on(x)) x.enabled = false; else delete x.enabled; }
  function flipProto(k: 'artnet_enabled' | 'sacn_enabled') { edited = true; if (draft[k] !== false) draft[k] = false; else delete draft[k]; }

  type Iface = { name: string; ip: string; loopback: boolean };
  let ifaces = $state<Iface[]>([]);
  $effect(() => { if (engine.connected) engine.send({ cmd: 'list_interfaces' }).then((x) => (ifaces = x)).catch(() => (ifaces = [])); });
  function setIface(ip: string | null) { edited = true; if (ip) draft.interface = ip; else delete draft.interface; }
  function setSource(v: string) { edited = true; const t = v.trim(); if (t) draft.sacn_source_name = t; else delete draft.sacn_source_name; }
  const stats = $derived(engine.snap?.output);
  const ov = $derived(stats?.overrides);

  async function apply() {
    try {
      await engine.send({ cmd: 'edit', op: 'set_output', output: $state.snapshot(draft) });
      msg = { text: 'Output updated; the engine sends with the new routes from the next frame.', error: false };
      edited = false;
    } catch (e) {
      msg = { text: (e as Error).message, error: true };
    }
  }
  function revert() { edited = false; draft = JSON.parse(norm(live)); msg = null; }
</script>

<div class="ed" oninput={() => (edited = true)}>
  <div class="head"><b>Network interface</b><span class="dim">where output leaves this machine</span></div>
  <div class="ifs">
    <button type="button" class="tile c" class:sel={!draft.interface} onclick={() => setIface(null)}>OS default</button>
    {#each ifaces as f}
      <button type="button" class="tile" class:sel={draft.interface === f.ip} onclick={() => setIface(f.ip)}>
        <span class="l">{f.name}{f.loopback ? ' (loopback)' : ''}</span><span class="n">{f.ip}</span>
      </button>
    {/each}
    {#if draft.interface && !ifaces.some((f) => f.ip === draft.interface)}
      <button type="button" class="tile sel"><span class="l">not on this machine</span><span class="n">{draft.interface}</span></button>
    {/if}
  </div>
  {#if ov?.interface}<div class="ovr pad">Overridden by command line: sending from {ov.interface}</div>{/if}
  {#if stats?.interface_error}<div class="err pad">{stats.interface_error}</div>{/if}

  <div class="head"><b>Art-Net</b>
    <button type="button" class="sw" class:on={draft.artnet_enabled !== false} onclick={() => flipProto('artnet_enabled')}>{draft.artnet_enabled !== false ? 'On' : 'Off'}</button>
    <span class="dim">one row per Pult universe; destination is a node IP or a broadcast address</span></div>
  <div class="src">
    <button type="button" class="sw" class:on={!!draft.artpoll_reply} onclick={() => { edited = true; if (draft.artpoll_reply) delete draft.artpoll_reply; else draft.artpoll_reply = true; }}>{draft.artpoll_reply ? 'On' : 'Off'}</button>
    <span>Answer ArtPoll</span>
    <span class="dim">lets nodes and tools discover Pult; holds UDP 6454, so leave it off when Capture runs on this machine</span>
  </div>
  {#if stats?.artpoll_error}<div class="err pad">ArtPoll: {stats.artpoll_error}</div>{/if}
  {#if ov?.artnet_dest}<div class="ovr pad">Overridden by command line: all Art-Net goes to {ov.artnet_dest}</div>{/if}
  <table>
    <thead><tr><th>On</th><th>Universe</th><th>Net</th><th>Sub</th><th>Uni</th><th class="dim">Port addr.</th><th>Destination</th><th></th></tr></thead>
    <tbody>
      {#each draft.artnet as r, i}
        <tr class:off={!on(r) || draft.artnet_enabled === false}>
          <td><button type="button" class="sw" class:on={on(r)} onclick={() => flip(r)} aria-label="Route on or off">{on(r) ? 'On' : 'Off'}</button></td>
          <td><input class="m n" type="number" min="1" bind:value={r.universe} aria-label="Pult universe" /></td>
          {#each [0, 1, 2] as k}
            <td><input class="m n s" type="number" min="0" max={k === 0 ? 127 : 15} value={part(r.port_address, k as 0 | 1 | 2)}
              oninput={(e) => setPart(r, k as 0 | 1 | 2, +(e.currentTarget as HTMLInputElement).value)} aria-label={['Net', 'Subnet', 'Universe'][k]} /></td>
          {/each}
          <td class="m dim">{r.port_address}</td>
          <td><input class="m ip" bind:value={r.destination} spellcheck="false" aria-label="Art-Net destination" /></td>
          <td><button type="button" class="x" onclick={() => { edited = true; draft.artnet.splice(i, 1); }} aria-label="Remove Art-Net route">Remove</button></td>
        </tr>
      {:else}
        <tr><td colspan="8" class="dim">No Art-Net output.</td></tr>
      {/each}
    </tbody>
  </table>
  <button type="button" class="tile c add" onclick={addArtnet}>Add Art-Net route</button>

  <div class="head"><b>sACN</b>
    <button type="button" class="sw" class:on={draft.sacn_enabled !== false} onclick={() => flipProto('sacn_enabled')}>{draft.sacn_enabled !== false ? 'On' : 'Off'}</button>
    <span class="dim">empty destination = multicast; priority 0-200, highest wins at the receiver</span></div>
  {#if ov?.no_sacn}<div class="ovr pad">Overridden by command line: sACN is off (--no-sacn)</div>{/if}
  <div class="src">
    <label for="sacn-src" class="dim">Source name</label>
    <input id="sacn-src" class="ip" value={draft.sacn_source_name ?? ''} placeholder="Pult" maxlength="63" spellcheck="false"
      oninput={(e) => setSource((e.currentTarget as HTMLInputElement).value)} />
  </div>
  <table>
    <thead><tr><th>On</th><th>Universe</th><th>sACN univ.</th><th>Destination</th><th>Priority</th><th></th></tr></thead>
    <tbody>
      {#each draft.sacn ?? [] as r, i}
        <tr class:off={!on(r) || draft.sacn_enabled === false}>
          <td><button type="button" class="sw" class:on={on(r)} onclick={() => flip(r)} aria-label="Route on or off">{on(r) ? 'On' : 'Off'}</button></td>
          <td><input class="m n" type="number" min="1" bind:value={r.universe} aria-label="Pult universe" /></td>
          <td><input class="m n" type="number" min="1" max="63999" bind:value={r.sacn_universe} aria-label="sACN universe" /></td>
          <td><input class="m ip" value={r.destination ?? ''} placeholder="multicast" spellcheck="false"
            oninput={(e) => setDest(r, (e.currentTarget as HTMLInputElement).value)} aria-label="sACN destination" /></td>
          <td><input class="m n" type="number" min="0" max="200" bind:value={r.priority} aria-label="sACN priority" /></td>
          <td><button type="button" class="x" onclick={() => { edited = true; draft.sacn!.splice(i, 1); }} aria-label="Remove sACN route">Remove</button></td>
        </tr>
      {:else}
        <tr><td colspan="6" class="dim">No sACN output.</td></tr>
      {/each}
    </tbody>
  </table>
  <button type="button" class="tile c add" onclick={addSacn}>Add sACN route</button>

  <div class="btns">
    <button type="button" class="tile c" class:sel={dirty} disabled={!dirty} onclick={apply}>Apply</button>
    <button type="button" class="tile c" disabled={!dirty} onclick={revert}>Revert</button>
    {#if dirty}<span class="yl">unapplied changes</span>{:else if msg}<span class={msg.error ? 'err' : 'pb'}>{msg.text}</span>{/if}
  </div>
  {#if dirty && msg?.error}<div class="err pad">{msg.text}</div>{/if}
</div>

<style>
  .ed { display: flex; flex-direction: column; }
  .head { display: flex; gap: 10px; align-items: baseline; padding: 8px 8px 4px; font-size: 11px; }
  .head b { color: #d6d6d6; font-size: 12px; }
  td { padding: 3px 4px; }
  input { height: 34px; background: #0d0d0d; border: 1px solid var(--tile-line); color: var(--bright); border-radius: 2px; padding: 0 6px; font-size: 13px; }
  input:focus { border-color: var(--sel-edge); outline: none; }
  .n { width: 62px; } .s { width: 46px; } .ip { width: 150px; }
  .x { height: 34px; padding: 0 10px; background: var(--tile); border: 1px solid var(--tile-line); border-radius: 2px; color: #a8a8a8; font-size: 11px; }
  .add { height: 36px; margin: 4px 4px 0; width: 180px; }
  .btns { display: flex; gap: 2px; align-items: center; padding: 10px 4px 4px; }
  .btns .tile { width: 110px; height: 44px; }
  .btns .tile:disabled { opacity: .35; }
  .btns span { padding-left: 10px; font-size: 11px; }
  .pad { padding: 4px 8px; font-size: 11px; }
  .ovr { color: var(--sel); }
  .ifs { display: flex; flex-wrap: wrap; gap: 2px; padding: 0 4px; }
  .ifs .tile { height: 44px; min-width: 120px; }
  .sw { height: 26px; min-width: 44px; padding: 0 8px; border: 1px solid var(--tile-line); background: var(--tile); border-radius: 2px; font-size: 11px; color: var(--dim); }
  .sw.on { border-color: var(--run-line); color: var(--run); }
  tr.off input { opacity: .45; }
  .src { display: flex; gap: 10px; align-items: center; padding: 0 8px 4px; font-size: 11px; }
</style>
