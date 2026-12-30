<script lang="ts">
  // What reaches Pult: controllers, gamepads and another desk's DMX. What a control does is
  // drawn in Menu > Surfaces; a device here opens its surface.
  import '../center.css';
  import Icon from '../components/Icon.svelte';
  import SetCell from '../components/SetCell.svelte';
  import { controller } from '../lib/controller.svelte';
  import { openDevice, readControllers } from '../lib/controllers';
  import { engine } from '../lib/engine.svelte';
  import { screens } from '../lib/screen.svelte';
  import { scrollbar } from '../lib/scrollbar';
  import type { InputConfig, InputDevice } from '../lib/types';
  import { webControllers } from '../lib/webControllers.svelte';

  const inp = $derived(engine.snap?.input);
  const config = $derived<InputConfig>(engine.show?.input ?? { bindings: [] });
  const surfaces = $derived(readControllers(engine.show));
  let error = $state('');

  type Row = Pick<InputDevice, 'name' | 'kind' | 'online' | 'profile'>;
  const devices = $derived.by(() => {
    const all: Row[] = [...(inp?.devices ?? [])];
    // Gamepads this browser sees that have not sent anything yet.
    for (const name of controller.gamepads) if (!all.some((d) => d.name === name)) all.push({ name, kind: 'gamepad', online: true, profile: null });
    return all.sort((a, b) => Number(b.online) - Number(a.online));
  });
  const here = $derived(devices.filter((d) => d.online).length);
  const KIND = { midi: 'MIDI', hid: 'USB', dmx: 'DMX in', gamepad: 'Gamepad' };
  const onSurface = (name: string) => surfaces.filter((s) => s.device === name).map((s) => s.number).join(', ');

  const noUniverse = $derived(!!config.sacn_in && !config.sacn_in_universes?.length);
  const httpsUrl = `https://${location.hostname}:7443${location.pathname}`;
  const insecure = $derived(controller.wantsInput && webControllers.midi === 'insecure');
  const trouble = $derived([
    error, inp?.error, webControllers.error,
    controller.wantsInput && webControllers.midi === 'denied' && 'The browser was not allowed to use MIDI',
    controller.wantsInput && webControllers.midi === 'unsupported' && webControllers.hid === 'unsupported' && 'This browser can\'t read controllers, use Chrome, Edge or the Pult app',
  ].filter(Boolean) as string[]);

  async function set(patch: Partial<InputConfig>) {
    try { await engine.send({ cmd: 'set_input', input: { ...config, bindings: config.bindings ?? [], ...patch } }); error = ''; }
    catch (e) { error = (e as Error).message; }
  }
  /** Typing universes turns sACN in on, clearing them turns it off. */
  function universes(text: string) {
    const u = text.split(/[\s,]+/).map(Number).filter((n) => Number.isInteger(n) && n >= 1 && n <= 63999);
    set({ sacn_in_universes: u, sacn_in: u.length > 0 });
  }
  function open(name: string) { openDevice.name = name; screens.menu = 'controllers'; }
</script>

<div class="cp">
  <div class="mid">
    <section class="now">
      <div class="nm">{here ? `${here} device${here === 1 ? '' : 's'} connected` : 'No device connected'}</div>
      <div class="state">
        {#each trouble as t (t)}<div class="err">{t}</div>{/each}
        {#if insecure}<div class="warn">To read controllers plugged in here, open <a href={httpsUrl}>{httpsUrl}</a></div>
        {:else if !trouble.length}{here ? 'Tap a device to set what its controls do' : 'Plug in a controller, or press a button on a gamepad'}{/if}
      </div>
    </section>
    <div class="cells">
      <div class="half"><SetCell name="Keys and encoders go to" value={controller.takesInput ? 'This screen' : controller.otherTakes ? 'Another screen' : 'Not this screen'} on={controller.takesInput} toggle={() => (controller.takesInput = !controller.takesInput)} /></div>
      <div class="half"><SetCell name="USB controller (Kontrol F1)" value="Add" plain dead={!controller.wantsInput || webControllers.hid !== 'on'} hint="The browser asks once which one this screen may use" run={() => webControllers.addHid()} /></div>
      <SetCell name="Art-Net in" on={!!config.artnet_in} hint="Another desk controls Pult, UDP 6454" toggle={() => set({ artnet_in: !config.artnet_in })} />
      <SetCell name="sACN in" on={!!config.sacn_in} hint="Another desk controls Pult" toggle={() => set({ sacn_in: !config.sacn_in })} />
      <label class="f half"><span class="n" class:warn={noUniverse}>{noUniverse ? 'sACN in needs a universe' : 'sACN universes in'}</span><input value={(config.sacn_in_universes ?? []).join(' ')} placeholder="None" inputmode="numeric" autocomplete="off" data-calc="off" onchange={(e) => universes(e.currentTarget.value)} /></label>
    </div>
    <div class="list" use:scrollbar>
      {#each devices as d (d.name)}
        {@const s = onSurface(d.name)}
        <button type="button" class="r" class:off={!d.online} onclick={() => open(d.name)}>
          <span class="who"><b>{d.name}</b><small>{KIND[d.kind]}</small></span>
          <span class="con">{d.online ? 'Connected' : 'Not connected'}</span>
          <span class="sf">{s ? `Surface ${s}` : 'No surface yet'}</span><Icon n="right" />
        </button>
      {/each}
    </div>
  </div>
</div>

<style>
  .warn { color: var(--sel); } .warn a { color: inherit; }
  .r { width: 100%; min-height: 60px; display: grid; grid-template-columns: minmax(0, 1fr) 110px 110px auto; align-items: center; gap: 12px; padding: 0 16px; border: 0; border-bottom: 1px solid #232323; border-radius: 0; background: none; text-align: left; font: inherit; font-size: 15px; color: #c4c4c4; }
  .who { min-width: 0; display: flex; flex-direction: column; gap: 2px; } .who > * { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .who b { font-size: 16px; font-weight: 600; color: #eee; } .who small { font-size: 13px; color: #8a8a8a; }
  .con { color: #8fd69a; } .off .con, .off b, .off .sf { color: #7a7a7a; }
</style>
