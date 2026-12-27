<script lang="ts">
  // A preset's own settings (MA3 Edit Setting on a preset, Swipey Settings):
  // its Preset Mode, which later Stores and Updates without a typed option
  // use. It wins over the Store settings' default.
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { presetAddress, type Preset } from '../lib/types';
  import { fixedLevels, presetMode } from '../lib/presetSteps';
  import Icon from './Icon.svelte';

  const p = $derived(ui.presetSettings == null ? undefined : engine.show?.presets.find((x) => x.id === ui.presetSettings));
  const close = () => (ui.presetSettings = null);
  type Mode = NonNullable<Preset['mode']>;
  const MODES: { v: Mode; l: string }[] = [{ v: 'selective', l: 'Selective' }, { v: 'global', l: 'Global' }, { v: 'universal', l: 'Universal' }];
  // Which levels hold fixed values: universal, global (per type), selective (per fixture).
  const held = $derived.by(() => {
    if (!p) return [] as string[];
    const f = fixedLevels(p);
    return [Object.keys(f.shared).length > 0 && 'universal', Object.keys(f.types).length > 0 && 'global', Object.keys(f.fixtures).length > 0 && 'selective'].filter(Boolean) as string[];
  });
  function set(m: Mode) {
    if (!p) return;
    engine.send({ cmd: 'edit', op: 'put_preset', preset: { ...$state.snapshot(p), mode: m } }).catch((e) => (ui.echo = { text: e.message, error: true }));
  }
  function onKey(e: KeyboardEvent) { if (p && e.key === 'Escape') close(); }
</script>

<svelte:window onkeydown={onKey} />

{#if p}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="veil" onclick={close}></div>
  <div class="pop" role="dialog" aria-label="Preset settings">
    <div class="ph">Preset {presetAddress(p)} {p.name} <span class="dim">settings</span><span style="flex:1"></span>
      <button type="button" class="btn" onclick={close} aria-label="Close"><Icon n="close" /></button></div>
    <div class="row">
      <span class="lab">Preset Mode<small>this preset, over Store settings</small></span>
      <div class="seg">
        {#each MODES as m}
          <button type="button" class="tile" class:sel={presetMode(p) === m.v} onclick={() => set(m.v)}><span class="l">{m.l}</span></button>
        {/each}
      </div>
    </div>
    <div class="dim foot">Store and Update into this preset write in this mode unless you type /selective, /global or /universal. Changing it keeps the values already stored{#if held.length}: it holds {held.join(', ')} data{/if}.</div>
  </div>
{/if}

<style>
  .veil { position: fixed; inset: 0; z-index: 30; background: rgba(0, 0, 0, .35); }
  .pop { position: fixed; z-index: 31; left: 50%; top: 18%; transform: translateX(-50%); width: min(560px, 96vw); max-height: 84vh; overflow: auto;
    background: #171717; border: 1px solid #444; box-shadow: 0 12px 40px rgba(0, 0, 0, .7); display: flex; flex-direction: column; font-size: 12px; }
  .ph { height: 40px; flex: none; display: flex; align-items: center; gap: 6px; padding: 0 4px 0 12px; background: #202020; border-bottom: 1px solid #333; font-weight: 600; color: #e0e0e0; }
  .ph .dim { font-weight: 400; font-size: 11px; }
  .btn { height: 32px; min-width: 40px; background: #1f1f1f; border: 1px solid #363636; color: #d6d6d6; border-radius: 2px; padding: 0 10px; font-size: 11px; }
  .row { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; padding: 10px 10px 6px; }
  .lab { width: 150px; flex: none; color: #a8a8a8; display: flex; flex-direction: column; }
  .lab small { font-size: 10px; color: #8f8f8f; }
  .seg { display: flex; flex-wrap: wrap; gap: 3px; }
  .seg .tile { height: 44px; width: 84px; justify-content: center; }
  .seg .l { font-size: 13px; }
  .foot { padding: 4px 10px 10px; font-size: 11px; line-height: 1.45; }
  @media (max-width: 520px) { .lab { width: 100%; } }
</style>
