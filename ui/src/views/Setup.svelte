<script lang="ts">
  import { engine } from '../lib/engine.svelte';
  import { device } from '../lib/device.svelte';
  import Window from '../components/Window.svelte';
  import OutputEditor from '../components/OutputEditor.svelte';

  type Version = { version: number; path: string };
  type ShowInfo = { slug: string; name: string; latest: number; versions: number };
  let shows = $state<ShowInfo[]>([]);
  let confirmShow = $state<string | null>(null);
  const snap = $derived(engine.snap);
  const show = $derived(engine.show);
  let versions = $state<Version[]>([]);
  let msg = $state<{ text: string; error: boolean } | null>(null);
  let confirmLoad = $state<number | null>(null);

  async function refresh() {
    try { versions = (await engine.send({ cmd: 'list_versions' })).reverse(); }
    catch { versions = []; }
    try { shows = await engine.send({ cmd: 'list_shows' }); }
    catch { shows = []; }
  }
  $effect(() => { if (engine.connected) refresh(); });

  async function act(f: () => Promise<string>) {
    try { msg = { text: await f(), error: false }; }
    catch (e) { msg = { text: (e as Error).message, error: true }; }
    refresh();
  }
  const save = () => act(async () => { const v = await engine.send({ cmd: 'save_show' }); return `Saved version ${v.version}`; });
  function load(v: number) {
    // Loading resets playback and the programmer, so it takes a second tap.
    if (confirmLoad !== v) { confirmLoad = v; return; }
    confirmLoad = null;
    act(async () => { await engine.send({ cmd: 'load_show', version: v }); return `Loaded version ${v}`; });
  }
  function loadShow(s: ShowInfo) {
    if (confirmShow !== s.slug) { confirmShow = s.slug; return; }
    confirmShow = null;
    act(async () => { await engine.send({ cmd: 'load_show', name: s.name }); return `Loaded ${s.name} v${s.latest}`; });
  }
  const o = $derived(snap?.output);

  // Round trip to the engine, measured while Setup is open.
  $effect(() => {
    if (!engine.connected) return;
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

<div class="setup">
  <div class="col">
    <Window title="Show" info={show?.name ?? ''}>
      <div class="kv">
        <span class="dim">Name</span><span>{show?.name}</span>
        <span class="dim">Saved version</span><span class="m">{snap?.show.version ?? 'never saved'}</span>
        <span class="dim">Unsaved changes</span><span class={snap?.show.dirty ? 'yl' : ''}>{snap?.show.dirty ? 'yes' : 'no'}</span>
        <span class="dim">Contents</span><span>{show?.fixtures.length} fixtures, {show?.groups.length} groups, {show?.presets.length} presets, {show?.sequences.length} sequences, {show?.executors.length} executors</span>
      </div>
      <div class="btns">
        <button type="button" class="tile c sel" onclick={save}>Save</button>
        <button type="button" class="tile c" onclick={() => act(async () => { await engine.send({ cmd: 'oops' }); return 'Undid the last show change'; })}>Oops</button>
        {#if msg}<span class={msg.error ? 'err' : 'pb'}>{msg.text}</span>{/if}
      </div>
    </Window>
    <Window title="Shows" info="saved in the engine's show folder">
      <table>
        <thead><tr><th>Show</th><th>Latest</th><th>Versions</th><th></th></tr></thead>
        <tbody>
          {#each shows as s (s.slug)}
            <tr class={s.name === show?.name ? 'cur' : ''}>
              <td>{s.name}</td><td class="m">v{String(s.latest).padStart(4, '0')}</td><td class="m">{s.versions}</td>
              <td><button type="button" class="tile c load" class:sel={confirmShow === s.slug} onclick={() => loadShow(s)}>{confirmShow === s.slug ? 'Tap again to load' : 'Load latest'}</button></td>
            </tr>
          {:else}
            <tr><td colspan="4" class="dim">No saved shows yet.</td></tr>
          {/each}
        </tbody>
      </table>
    </Window>
    <Window title="Versions of {show?.name ?? ''}" info="every save is a new file; nothing is overwritten" style="flex:1">
      <table>
        <thead><tr><th>Version</th><th>File</th><th></th></tr></thead>
        <tbody>
          {#each versions as v (v.version)}
            <tr class={v.version === snap?.show.version ? 'cur' : ''}>
              <td class="m">v{String(v.version).padStart(4, '0')}</td><td class="m dim">{v.path}</td>
              <td><button type="button" class="tile c load" class:sel={confirmLoad === v.version} onclick={() => load(v.version)}>{confirmLoad === v.version ? 'Tap again to load' : 'Load'}</button></td>
            </tr>
          {:else}
            <tr><td colspan="3" class="dim">No saved versions yet.</td></tr>
          {/each}
        </tbody>
      </table>
    </Window>
    <Window title="Engine" style="flex:none">
      <div class="kv">
        <span class="dim">Connection</span><span class={engine.connected ? 'pb' : 'err'}>{engine.connected ? 'connected' : 'reconnecting…'}</span>
        <span class="dim">Engine version</span><span class="m">{engine.version}</span>
        <span class="dim">Address</span><span class="m">{location.host}</span>
        <span class="dim">Engine time</span><span class="m">{snap?.time.toFixed(1)} s</span>
      </div>
    </Window>
  </div>
  <div class="col side">
    <Window title="This screen" info="touch, wake lock and latency of the device showing Pult" style="flex:none">
      <div class="kv">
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
    <Window title="Output" info="routes are part of the show; Apply sends them to the engine" style="flex:1">
      <OutputEditor />
      <div class="kv">
        <span class="dim">Frame rate</span><span class="m">{o?.fps.toFixed(1)} Hz</span>
        <span class="dim">Worst lateness (1 s)</span><span class="m">{o?.max_late_ms.toFixed(1)} ms</span>
        <span class="dim">Packets sent</span><span class="m">{o?.packets_sent}</span>
        <span class="dim">Send errors</span><span class="m {o?.send_errors ? 'err' : ''}">{o?.send_errors}</span>
        <span class="dim">Sending from</span><span class="m">{o?.interface === '0.0.0.0' ? 'OS default' : o?.interface}{o?.artnet_source_port ? ` · Art-Net port ${o.artnet_source_port}` : ''}</span>
        <span class="dim">ArtPoll</span><span class="m {o?.artpoll_error ? 'err' : ''}">{o?.artpoll_error ?? (o?.artpoll_listening ? 'answering on 6454' : 'off')}</span>
        <span class="dim">sACN CID</span><span class="m">{o?.sacn_cid}</span>
      </div>
    </Window>
  </div>
</div>

<style>
  .setup { flex: 1; min-height: 0; display: flex; gap: 2px; }
  .col { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .side { width: 640px; flex: none; }
  .kv { display: grid; grid-template-columns: 160px 1fr; gap: 6px 12px; padding: 10px; font-size: 12px; }
  .btns { display: flex; gap: 2px; align-items: center; padding: 0 3px 3px; }
  .btns .tile { width: 120px; height: 46px; }
  .btns span { padding-left: 10px; }
  .load { height: 40px; width: 140px; }
</style>
