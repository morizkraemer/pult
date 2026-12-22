<script lang="ts">
  // MA3 Menu > Output configuration (DMX protocols): interface, Art-Net and sACN routes, plus live output stats.
  import { engine } from '../lib/engine.svelte';
  import Window from '../components/Window.svelte';
  import OutputAwaySetting from '../components/OutputAwaySetting.svelte';
  import OutputEditor from '../components/OutputEditor.svelte';

  const o = $derived(engine.connected ? engine.snap?.output : undefined);
  const dash = '–';
</script>

<div class="page">
  <Window title="Output configuration" info="routes are part of the show; Apply sends them to the engine" style="flex:1">
    <OutputAwaySetting />
    <OutputEditor />
  </Window>
  <Window title="Output status" info="live" style="flex:none;width:340px">
    <div class="kv">
      <span class="dim">Engine</span><span class={engine.connected ? 'pb' : 'err'}>{engine.connected ? 'connected' : 'reconnecting…'}</span>
      <span class="dim">Frame rate</span><span class="m">{o ? `${o.fps.toFixed(1)} Hz` : dash}</span>
      <span class="dim">Worst lateness (1 s)</span><span class="m">{o ? `${o.max_late_ms.toFixed(1)} ms` : dash}</span>
      <span class="dim">Packets sent</span><span class="m">{o?.packets_sent ?? dash}</span>
      <span class="dim">Send errors</span><span class="m {o?.send_errors ? 'err' : ''}">{o?.send_errors ?? dash}</span>
      <span class="dim">Sending from</span><span class="m">{o ? `${o.interface === '0.0.0.0' ? 'OS default' : o.interface}${o.artnet_source_port ? ` · port ${o.artnet_source_port}` : ''}` : dash}</span>
      <span class="dim">ArtPoll</span><span class="m {o?.artpoll_error ? 'err' : ''}">{o ? (o.artpoll_error ?? (o.artpoll_listening ? 'answering on 6454' : 'off')) : dash}</span>
      <span class="dim">sACN CID</span><span class="m cid">{o?.sacn_cid ?? dash}</span>
    </div>
  </Window>
</div>

<style>
  .page { flex: 1; min-height: 0; display: flex; gap: 2px; }
  .kv { display: grid; grid-template-columns: 140px 1fr; gap: 8px 12px; padding: 10px; font-size: 12px; }
  .cid { word-break: break-all; }
  @media (max-width: 900px) { .page { flex-direction: column; } .page > :global(.win:last-child) { width: auto !important; } }
</style>
