<script lang="ts">
  // The engine dot in the header: where this device is connected, how fast it answers, and
  // whether the device stays awake.
  import { device } from '../lib/device.svelte';
  import { engine } from '../lib/engine.svelte';
  import BigPop from './BigPop.svelte';

  let { onClose }: { onClose: () => void } = $props();
  // Way to the engine and back, measured while this is open.
  $effect(() => {
    if (!engine.connected) { device.rtt = null; return; }
    const ping = async () => { const t = performance.now(); try { await engine.send({ cmd: 'ping' }); device.rtt = performance.now() - t; } catch { device.rtt = null; } };
    ping();
    const t = setInterval(ping, 1000);
    return () => clearInterval(t);
  });
  const AWAKE: Record<typeof device.wakeLock, string> = { held: 'Yes', released: 'After a tap', unsupported: 'Not in this browser', insecure: 'Needs https', failed: 'Refused by the browser' };
  const rows = $derived([
    ['Address', location.host], ['Answers in', device.rtt == null ? '–' : `${device.rtt.toFixed(1)} ms`], ['Engine version', engine.version || '–'],
    ['This device stays awake', AWAKE[device.wakeLock]], ['Touch', device.touchPoints ? `${device.touchPoints} finger${device.touchPoints === 1 ? '' : 's'}` : 'None'],
  ]);
</script>

<BigPop no="Engine" name={engine.connected ? 'Connected' : 'Reconnecting'} color={engine.connected ? '#2c5a38' : '#7a3030'} size="card" {onClose}>
  <dl>{#each rows as [k, v] (k)}<div><dt>{k}</dt><dd>{v}</dd></div>{/each}</dl>
</BigPop>

<style>
  dl { margin: 0; } div { min-height: 52px; display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 0 16px; border-bottom: 1px solid #232323; font-size: 15px; }
  dt { color: #a8a8a8; } dd { margin: 0; font-size: 16px; font-weight: 600; color: #fff; font-variant-numeric: tabular-nums; }
</style>
