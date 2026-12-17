<script lang="ts">
  // MA3 Menu > Network: the engine (session host), the screens connected to it with their rights, and this device.
  import { engine } from '../lib/engine.svelte';
  import { bpmSources } from '../lib/bpmSource.svelte';
  import { decks } from '../lib/decks.svelte';
  import { device } from '../lib/device.svelte';
  import Window from '../components/Window.svelte';
  import { screens } from '../lib/screen.svelte';
  import { rights, rightsOf, RIGHTS } from '../lib/rights.svelte';
  import type { ClientInfo, Rights } from '../lib/types';

  // Connected screens, refreshed while this page is open.
  let clients = $state<ClientInfo[]>([]);
  let rightsMsg = $state('');
  // Look for linkscope while this page is open, to show what was found.
  $effect(() => decks.use());
  const ls = $derived(decks.status);
  const lsText = $derived(ls.state === 'connected' ? `connected${ls.host ? ` to ${ls.host}` : ''} (${ls.address}), ${decks.players.length} player${decks.players.length === 1 ? '' : 's'}`
    : ls.state === 'searching' ? 'searching the network…' : ls.state === 'connecting' ? `connecting to ${ls.host ?? ls.address}…` : `${ls.address}: ${ls.error}`);
  $effect(() => {
    if (!engine.connected) return;
    const load = () => engine.send({ cmd: 'list_clients' }).then((c) => (clients = c)).catch(() => (clients = []));
    load();
    const t = setInterval(load, 2000);
    return () => clearInterval(t);
  });
  const show = $derived(engine.show);
  const snap = $derived(engine.snap);
  // Every screen number in use: connected, or with a layout or rights in the show.
  const screenNumbers = $derived([...new Set([
    ...clients.flatMap((c) => (c.screen != null ? [c.screen] : [])),
    ...Object.keys(show?.ui ?? {}).flatMap((k) => /^screen\.(\d+)$/.exec(k)?.[1] ?? []).map(Number),
    ...Object.keys((show?.ui?.rights as object | undefined) ?? {}).map(Number),
  ])].sort((a, b) => a - b));
  const viewName = (n: number) => { const id = screens.screenOf(n).view; return id == null ? '–' : screens.views.find((v) => v.id === id)?.name ?? `View ${id}`; };
  function setRights(n: number, r: Rights) {
    rights.set(n, r).then(() => (rightsMsg = '')).catch((e) => (rightsMsg = e.message));
  }

  // Round trip to the engine, measured while this page is open.
  $effect(() => {
    if (!engine.connected) { device.rtt = null; return; }
    const t = setInterval(async () => {
      const t0 = performance.now();
      try { await engine.send({ cmd: 'ping' }); device.rtt = performance.now() - t0; } catch { device.rtt = null; }
    }, 1000);
    return () => clearInterval(t);
  });
  const WAKE: Record<typeof device.wakeLock, string> = {
    held: 'on, the screen stays awake',
    released: 'off (tap anywhere to turn on)',
    unsupported: 'not supported by this browser',
    insecure: 'needs https (or localhost)',
    failed: 'refused by the browser',
  };
</script>

<div class="page">
  <Window title="Connected screens" info="rights belong to the screen number; this machine itself always has Full" style="flex:1">
    <table>
      <thead><tr><th>Screen</th><th>Devices</th><th>View</th><th>Rights</th></tr></thead>
      <tbody>
        {#each screenNumbers as n (n)}
          {@const here = clients.filter((c) => c.screen === n)}
          {@const r = rightsOf(show?.ui, n)}
          <tr class={n === screens.number ? 'cur' : ''}>
            <td class="m">{n}</td>
            <td>{#each here as c}<div><span class="m">{c.addr}</span> <span class="dim">{c.device}{c.local ? ' · this machine' : ''}</span></div>{:else}<span class="dim">not connected</span>{/each}</td>
            <td>{viewName(n)}</td>
            <td class="rt">
              {#each RIGHTS as x}
                <button type="button" class="tile c rb" class:sel={r === x.id} disabled={!rights.full} title={x.info} onclick={() => setRights(n, x.id)}>{x.name}</button>
              {/each}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
    {#if clients.some((c) => c.screen == null)}<div class="kv"><span class="dim">Other connections</span><span class="m">{clients.filter((c) => c.screen == null).map((c) => c.addr).join(', ')}</span></div>{/if}
    {#if rightsMsg}<div class="kv"><span></span><span class="err">{rightsMsg}</span></div>{/if}
    <div class="legend">
      {#each RIGHTS as x}<div><b>{x.name}</b><span class="dim">{x.info}</span></div>{/each}
      {#if !rights.full}<div><b></b><span class="yl">Only a Full screen can change rights.</span></div>{/if}
    </div>
  </Window>
  <div class="side">
    <Window title="Engine" info="the pultd every screen connects to" style="flex:none">
      <div class="kv">
        <span class="dim">Connection</span><span class={engine.connected ? 'pb' : 'err'}>{engine.connected ? 'connected' : 'reconnecting… (is pultd still running?)'}</span>
        <span class="dim">Address</span><span class="m">{location.host}</span>
        <span class="dim">Engine version</span><span class="m">{engine.version}</span>
        <span class="dim">Engine time</span><span class="m">{engine.connected && snap ? `${snap.time.toFixed(1)} s` : '–'}</span>
      </div>
    </Window>
    <Window title="Ableton Link" info="tempo from DJ software and apps on this network; speed masters set to Link follow it" style="flex:none">
      <div class="kv">
        <span class="dim">Link</span><span class={bpmSources.error ? 'err' : bpmSources.linkOn ? 'pb' : 'dim'}>{bpmSources.error ?? (bpmSources.linkOn ? 'on, listening to the Link session' : 'off')}</span>
        <span class="dim">Link apps</span><span class="m">{bpmSources.linkOn ? (bpmSources.peers ? bpmSources.peers : 'none found') : '–'}</span>
        <span class="dim">Session tempo</span><span class="m">{bpmSources.linkOn && bpmSources.tempo != null ? `${bpmSources.tempo.toFixed(1)} BPM` : '–'}</span>
        <span class="dim">Followed by</span><span class="m">{bpmSources.followers().map((n) => `Speed 3.${n}`).join(', ') || 'no speed master'}</span>
      </div>
      <div class="btns">
        <button type="button" class="tile c" class:sel={bpmSources.linkOn} onclick={() => bpmSources.setLinkOn(!bpmSources.linkOn)}>{bpmSources.linkOn ? 'Link on' : 'Link off'}</button>
        <span class="dim note">Pult only listens: it doesn't show up as a Link app and never changes the tempo.</span>
      </div>
    </Window>
    <Window title="linkscope" info="Pro DJ Link players for the DJ decks window; linkscope runs as its own app on the DJ network" style="flex:none">
      <div class="kv">
        <span class="dim">linkscope</span><span class={ls.state === 'connected' ? 'pb' : ls.state === 'error' ? 'err' : 'dim'}>{lsText}</span>
        <span class="dim">Address</span><span><input class="m" value={decks.address} placeholder="find on the network" onchange={(e) => decks.setAddress(e.currentTarget.value)} autocomplete="off" spellcheck="false" data-calc="off" aria-label="linkscope address" /></span>
      </div>
      <div class="btns">
        <span class="dim note">Empty = Pult finds linkscope on its own. Or type host:port, e.g. 192.168.1.20:8080.</span>
      </div>
    </Window>
    <Window title="This screen" info="touch, wake lock and latency of this device" style="flex:1">
      <div class="kv">
        <span class="dim">Screen number</span><span class="m">{screens.number}</span>
        <span class="dim">Touch</span><span class="m">{device.touchPoints ? `${device.touchPoints} point${device.touchPoints === 1 ? '' : 's'}${device.touchPoints === 1 ? ' (no multi-touch)' : ''}` : 'none'}</span>
        <span class="dim">Secure context</span><span class={device.secure ? '' : 'yl'}>{device.secure ? 'yes' : 'no: wake lock and app install need https'}</span>
        <span class="dim">Wake lock</span><span class={device.wakeLock === 'held' ? 'pb' : 'yl'}>{WAKE[device.wakeLock]}</span>
        <span class="dim">Engine round trip</span><span class="m">{device.rtt === null ? '–' : `${device.rtt.toFixed(1)} ms`}</span>
      </div>
      <div class="btns">
        {#if device.canFullscreen}
          <button type="button" class="tile c" class:sel={device.fullscreen} onclick={() => device.toggleFullscreen()}>{device.fullscreen ? 'Exit fullscreen' : 'Fullscreen'}</button>
        {/if}
      </div>
    </Window>
  </div>
</div>

<style>
  .page { flex: 1; min-height: 0; display: flex; gap: 2px; }
  .side { width: 420px; flex: none; display: flex; flex-direction: column; gap: 2px; }
  .kv { display: grid; grid-template-columns: 140px 1fr; gap: 6px 12px; padding: 10px; font-size: 12px; }
  .btns { display: flex; gap: 2px; align-items: center; padding: 0 3px 3px; }
  .btns .tile { width: 140px; height: 46px; }
  .note { font-size: 11px; padding: 0 8px; }
  .rt { display: flex; gap: 2px; }
  .rb { height: 40px; padding: 0 10px; width: auto; }
  .legend { display: grid; grid-template-columns: 140px 1fr; gap: 6px 12px; padding: 14px 10px; font-size: 12px; }
  .legend div { display: contents; }
  @media (max-width: 900px) { .page { flex-direction: column; overflow: auto; } .side { width: auto; } }
</style>
