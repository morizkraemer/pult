<script lang="ts">
  // MA3 Menu > Network, with Pult's input devices: everything connected to this pultd. Screens
  // (a screen opens its step: rights, and what this device can do), controllers (a controller
  // opens its surface) and what comes in over the network.
  import '../center.css';
  import Icon from '../components/Icon.svelte';
  import SetCell from '../components/SetCell.svelte';
  import { bpmSources } from '../lib/bpmSource.svelte';
  import { controller } from '../lib/controller.svelte';
  import { openDevice, readControllers } from '../lib/controllers';
  import { decks } from '../lib/decks.svelte';
  import { device } from '../lib/device.svelte';
  import { engine } from '../lib/engine.svelte';
  import { rights, rightsOf, RIGHTS } from '../lib/rights.svelte';
  import { screens } from '../lib/screen.svelte';
  import { scrollbar } from '../lib/scrollbar';
  import type { ClientInfo, InputConfig, InputDevice, Rights } from '../lib/types';
  import { webControllers } from '../lib/webControllers.svelte';

  const show = $derived(engine.show);
  const inp = $derived(engine.snap?.input);
  const config = $derived<InputConfig>(show?.input ?? { bindings: [] });
  let error = $state('');
  const send = (p: Promise<unknown>) => p.then(() => (error = '')).catch((e) => (error = (e as Error).message));

  // ---- Screens, and the way to the engine, measured while the page is open
  let clients = $state<ClientInfo[]>([]);
  $effect(() => {
    if (!engine.connected) { device.rtt = null; return; }
    const load = async () => {
      const t0 = performance.now();
      try { await engine.send({ cmd: 'ping' }); device.rtt = performance.now() - t0; clients = await engine.send({ cmd: 'list_clients' }); } catch { device.rtt = null; clients = []; }
    };
    load();
    const t = setInterval(load, 2000);
    return () => clearInterval(t);
  });
  /** Every screen number in use: connected, or with a layout or rights in the show. */
  const all = $derived([...new Set([
    ...clients.flatMap((c) => (c.screen != null ? [c.screen] : [])),
    ...Object.keys(show?.ui ?? {}).flatMap((k) => /^screen\.(\d+)$/.exec(k)?.[1] ?? []).map(Number),
    ...Object.keys((show?.ui?.rights as object | undefined) ?? {}).map(Number),
  ])].sort((a, b) => a - b).map((n) => ({ n, on: clients.filter((c) => c.screen === n) })));
  const screenOn = $derived(all.filter((s) => s.on.length).length);
  const viewName = (n: number) => { const id = screens.screenOf(n).view; return id == null ? 'No view' : screens.views.find((v) => v.id === id)?.name ?? `View ${id}`; };
  const rightsName = (n: number) => RIGHTS.find((r) => r.id === rightsOf(show?.ui, n))?.name;
  let step = $state<number | null>(null);
  const mine = $derived(step === screens.number);
  const keysTo = $derived(controller.takesInput ? 'This screen' : controller.otherTakes ? 'Another screen' : 'Not this screen');
  const AWAKE: Record<typeof device.wakeLock, string> = { held: 'Yes', released: 'After a tap', unsupported: 'Not here', insecure: 'Needs https', failed: 'Refused' };

  // ---- Controllers
  type Row = Pick<InputDevice, 'name' | 'kind' | 'online'>;
  const devices = $derived.by(() => {
    const list: Row[] = [...(inp?.devices ?? [])];
    // Gamepads this browser sees that have not sent anything yet.
    for (const name of controller.gamepads) if (!list.some((d) => d.name === name)) list.push({ name, kind: 'gamepad', online: true });
    return list.sort((a, b) => Number(b.online) - Number(a.online));
  });
  const KIND = { midi: 'MIDI', hid: 'USB', dmx: 'DMX in', gamepad: 'Gamepad' };
  const surfaces = $derived(readControllers(show));
  const onSurface = (name: string) => surfaces.filter((s) => s.device === name).map((s) => s.number).join(', ');
  function open(name: string) { openDevice.name = name; screens.menu = 'controllers'; }
  const httpsUrl = `https://${location.hostname}:7443${location.pathname}`;
  const insecure = $derived(controller.wantsInput && webControllers.midi === 'insecure');

  // ---- In from the network
  const setInput = (patch: Partial<InputConfig>) => send(engine.send({ cmd: 'set_input', input: { ...config, bindings: config.bindings ?? [], ...patch } }));
  /** Typing universes turns sACN in on, clearing them turns it off. */
  function universes(text: string) {
    const u = text.split(/[\s,]+/).map(Number).filter((n) => Number.isInteger(n) && n >= 1 && n <= 63999);
    setInput({ sacn_in_universes: u, sacn_in: u.length > 0 });
  }
  const noUniverse = $derived(!!config.sacn_in && !config.sacn_in_universes?.length);
  // Looks for linkscope while the page is open.
  $effect(() => decks.use());
  const LS = { connected: 'connected', searching: 'searching', connecting: 'connecting', error: 'no answer' } as Record<string, string>;

  const trouble = $derived([
    error, inp?.error, bpmSources.error, webControllers.error,
    controller.wantsInput && webControllers.midi === 'denied' && 'The browser was not allowed to use MIDI',
    controller.wantsInput && webControllers.midi === 'unsupported' && webControllers.hid === 'unsupported' && 'This browser can\'t read controllers, use Chrome, Edge or the Pult app',
  ].filter(Boolean) as string[]);
</script>

<div class="cp">
  <div class="mid" use:scrollbar>
    {#if step != null}
      {@const n = step}
      <header><button type="button" class="k back" onclick={() => (step = null)}><Icon n="left" /><span>Back</span></button><h3>Screen {n}</h3></header>
      <div class="list who1">
        {#each clients.filter((c) => c.screen === n) as c (c.addr)}<div class="r"><span class="who"><b>{c.device}</b><small>{c.addr}</small></span><span class="con">{c.local ? 'Engine\'s computer' : 'Connected'}</span></div>
        {:else}<div class="r off"><span class="who"><b>Not connected</b></span></div>{/each}
      </div>
      <h4>What it may do</h4>
      <div class="list">
        {#each RIGHTS as x (x.id)}
          {@const on = rightsOf(show?.ui, n) === x.id}
          <button type="button" class="r rg" class:pick={on} aria-pressed={on} disabled={!rights.full} onclick={() => send(rights.set(n, x.id as Rights))}><b>{x.name}</b><span>{x.info}</span></button>
        {/each}
      </div>
      {#if !rights.full}<div class="warn">Only a Full screen can change this</div>{/if}
      <h4>On the screen itself</h4>
      <div class="cells">
        <div class="half"><SetCell name="Keys and encoders go to" value={mine ? keysTo : 'Set on that screen'} on={mine && controller.takesInput} dead={!mine} off={!mine} toggle={() => (controller.takesInput = !controller.takesInput)} /></div>
        <div class="half"><SetCell name="Full screen" value={mine ? '' : 'Set on that screen'} on={mine && device.fullscreen} dead={!mine || !device.canFullscreen} off={!mine || !device.canFullscreen} toggle={() => device.toggleFullscreen()} /></div>
      </div>
      <div class="has">{#if mine}<span>Stays awake: <b>{AWAKE[device.wakeLock]}</b></span><span>Touch: <b>{device.touchPoints ? `${device.touchPoints} finger${device.touchPoints === 1 ? '' : 's'}` : 'None'}</b></span><span>Way to the engine: <b>{device.rtt == null ? '–' : `${device.rtt.toFixed(1)} ms`}</b></span>{/if}</div>
    {:else}
      <section class="now">
        <div class="nm">{engine.connected ? 'Connected' : 'Reconnecting'}</div>
        <div class="state">
          {#each trouble as t (t)}<div class="err">{t}</div>{/each}
          {#if insecure}<div class="warn">To read controllers plugged in here, open <a href={httpsUrl}>{httpsUrl}</a></div>
          {:else if !trouble.length}{engine.connected ? `To the engine at ${location.host}` : 'Is pultd still running?'}{/if}
        </div>
        <div class="has">{#each [[screenOn, screenOn === 1 ? 'screen' : 'screens'], [devices.filter((d) => d.online).length, 'controllers'], [device.rtt?.toFixed(1), 'ms to the engine'], [engine.version, 'engine version']] as [v, t] (t)}<span><b>{v ?? '–'}</b> {t}</span>{/each}</div>
      </section>
      <h4>Screens</h4>
      <div class="list">
        {#each all as s (s.n)}
          <button type="button" class="r" class:off={!s.on.length} onclick={() => (step = s.n)}>
            <span class="who"><b>Screen {s.n}{s.n === screens.number ? ', this one' : ''}</b><small>{viewName(s.n)}{s.n === screens.number && controller.takesInput ? ', gets the keys and encoders' : ''}</small></span>
            <span class="con">{s.on.length > 1 ? `${s.on.length} devices` : s.on.length ? 'Connected' : 'Not connected'}</span><span class="sf">{rightsName(s.n)}</span><Icon n="right" />
          </button>
        {/each}
      </div>
      <h4>Controllers</h4>
      <div class="list">
        {#each devices as d (d.name)}
          {@const s = onSurface(d.name)}
          <button type="button" class="r" class:off={!d.online} onclick={() => open(d.name)}>
            <span class="who"><b>{d.name}</b><small>{KIND[d.kind]}</small></span>
            <span class="con">{d.online ? 'Connected' : 'Not connected'}</span><span class="sf">{s ? `Surface ${s}` : 'No surface yet'}</span><Icon n="right" />
          </button>
        {/each}
        <button type="button" class="r add" disabled={!controller.wantsInput || webControllers.hid !== 'on'} title="MIDI is found by itself. The browser asks once which USB controller this screen may use" onclick={() => webControllers.addHid()}><Icon n="plus" /><span>Add a USB controller (Kontrol F1)</span></button>
      </div>
      <h4>In from the network</h4>
      <div class="cells">
        <SetCell name="Art-Net in" on={!!config.artnet_in} hint="Another desk controls Pult, UDP 6454" toggle={() => setInput({ artnet_in: !config.artnet_in })} />
        <SetCell name="sACN in" on={!!config.sacn_in} hint="Another desk controls Pult" toggle={() => setInput({ sacn_in: !config.sacn_in })} />
        <label class="f half"><span class="n" class:warn={noUniverse}>{noUniverse ? 'sACN in needs a universe' : 'sACN universes in'}</span><input value={(config.sacn_in_universes ?? []).join(' ')} placeholder="None" inputmode="numeric" autocomplete="off" data-calc="off" onchange={(e) => universes(e.currentTarget.value)} /></label>
        <div class="half"><SetCell name="Ableton Link{bpmSources.linkOn ? `, ${bpmSources.peers || 'no'} app${bpmSources.peers === 1 ? '' : 's'}` : ''}" value={bpmSources.linkOn ? (bpmSources.tempo != null ? `${bpmSources.tempo.toFixed(1)} BPM` : 'On') : 'Off'} on={bpmSources.linkOn} hint="Speed masters set to Link follow its tempo. Pult only listens" toggle={() => bpmSources.setLinkOn(!bpmSources.linkOn)} /></div>
        <label class="f half"><span class="n">linkscope (DJ decks), {LS[decks.status.state] ?? decks.status.state}</span><input value={decks.address} placeholder="Automatic" title="Empty: Pult looks for it. Or type host:port" autocomplete="off" spellcheck="false" data-calc="off" onchange={(e) => decks.setAddress(e.currentTarget.value)} /></label>
      </div>
    {/if}
  </div>
</div>

<style>
  .mid { overflow-y: auto; } .mid > :global(*) { flex-shrink: 0; }
  h4 { margin: 12px 0 0; padding-left: 16px; font-size: 14px; font-weight: 600; color: #a8a8a8; }
  .warn { color: var(--sel); } .warn a { color: inherit; }
  .r { width: 100%; min-height: 56px; display: grid; grid-template-columns: minmax(0, 1fr) 110px 110px auto; align-items: center; gap: 12px; padding: 0 16px; border: 0; border-bottom: 1px solid #232323; border-radius: 0; background: none; text-align: left; font: inherit; font-size: 15px; color: #c4c4c4; }
  .who { min-width: 0; display: flex; flex-direction: column; gap: 2px; } .who > * { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .r b { font-size: 16px; font-weight: 600; color: #eee; } .who small { font-size: 13px; color: #8a8a8a; }
  .con { color: #8fd69a; } .off .con, .off b, .off .sf { color: #7a7a7a; }
  .add { grid-template-columns: auto 1fr; } .add:disabled { color: #5c5c5c; }
  .who1 .r { grid-template-columns: minmax(0, 1fr) auto; }
  .rg span::first-letter { text-transform: uppercase; }
  .rg { grid-template-columns: 110px minmax(0, 1fr); padding: 10px 16px; line-height: 1.35; } .rg.pick, .rg.pick b { background: #4a3e14; color: var(--sel); }
</style>
