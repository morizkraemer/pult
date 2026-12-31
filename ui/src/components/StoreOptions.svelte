<script lang="ts">
  // The pop-up can open on the pointerdown of an executor key (Store, tap):
  // that press's click must not land on the veil and close it again, so the
  // veil only closes on a press that started on it (as LabelPopup does).
  let veilDown = false;
  // MA3's Store options pop-up: storing into a cue or preset that exists
  // asks Merge, Overwrite or Remove. Cues add Cue only (tracking sequences
  // keep the next cue as it was); presets add the preset mode (Selective =
  // per fixture, Global = per fixture type, Universal = every fixture).
  import { clearCloses } from '../lib/popups.svelte';
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { presetAddress } from '../lib/types';
  import { presetMode } from '../lib/presetSteps';
  import type { PresetRef, PresetScope } from '../lib/commandline';
  import type { PresetKind } from '../lib/types';
  import { FEATURE_GROUPS } from '../lib/attributes';
  import { storePrefs } from '../lib/storePrefs.svelte';
  import { cueNum } from '../lib/execDisplay';
  import Icon from './Icon.svelte';

  const ask = $derived(ui.storeAsk);
  const show = $derived(engine.show);
  let cueOnly = $state(false);
  // Skip tracked values (dot2-style, not MA3): what already tracks in is not stored.
  let skipTracked = $state(false);
  let scope = $state<PresetScope>('selective');
  // Store filter (MA3 Filter): only these feature groups; none = all.
  let filter = $state<PresetKind[]>([]);
  const toggle = (k: PresetKind) => (filter = filter.includes(k) ? filter.filter((x) => x !== k) : [...filter, k]);
  // Each new ask starts from what was typed (/cueonly, /global …), else
  // from the Store settings; a preset from its own mode.
  $effect(() => {
    if (!ask) return;
    const d = storePrefs.get();
    cueOnly = ask.kind === 'cue' ? ask.cueOnly ?? d.cueOnly : false;
    skipTracked = ask.kind === 'cue' ? ask.skipTracked ?? d.skipTracked : false;
    filter = ask.kind === 'cue' ? [...(ask.filter ?? [])] : [];
    scope = ask.kind === 'preset' ? ask.scope ?? presetModeOf(ask.preset) : 'selective';
  });
  const seq = $derived(ask?.kind === 'cue' ? show?.sequences.find((s) => s.id === ask.sequence) : undefined);
  const cue = $derived(ask?.kind === 'cue' ? seq?.cues.find((c) => c.number === ask.number) : undefined);
  const preset = $derived(ask?.kind === 'preset' ? show?.presets.find((p) => presetAddress(p) === ask.preset) : undefined);
  const close = () => (ui.storeAsk = null);
  function presetModeOf(a: PresetRef): PresetScope { const p = show?.presets.find((x) => presetAddress(x) === a || x.id === a); return p ? presetMode(p) : 'selective'; }
  const go = (mode: 'merge' | 'overwrite' | 'remove' | 'second') => ask && ui.store(ask, mode, ask.kind === 'cue' ? { cueOnly, skipTracked, filter } : { scope });
  const SCOPES: { v: PresetScope; l: string; d: string }[] = [
    { v: 'selective', l: 'Selective', d: 'these fixtures' },
    { v: 'global', l: 'Global', d: 'per fixture type' },
    { v: 'universal', l: 'Universal', d: 'every fixture' },
  ];
  function onKey(e: KeyboardEvent) {
    if (!ask) return;
    if (e.key === 'Escape') close();
  }
  clearCloses(() => !!ask, close, true);
</script>

<svelte:window onkeydown={onKey} />

{#if ask}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="veil" onpointerdown={() => (veilDown = true)} onclick={() => { if (veilDown) close(); veilDown = false; }}></div>
  <div class="pop" role="dialog" aria-label="Store options">
    <div class="ph">Store options
      <span class="dim">{#if ask.kind === 'cue'}{#if ask.second}Sequence {seq?.id} {seq?.name} holds one cue{:else}Cue {cueNum(ask.number)}{cue?.name ? ` ${cue.name}` : ''} · {seq?.id} {seq?.name} exists{/if}{:else}Preset {ask.preset}{preset ? ` ${preset.name}` : ''} exists{/if}</span>
      <span style="flex:1"></span><button type="button" class="btn" onclick={close} aria-label="Close"><Icon n="close" /></button></div>
    <div class="modes" class:five={ask.kind === 'cue' && ask.second}>
      {#if ask.kind === 'cue' && ask.second}
        <button type="button" class="tile" onclick={() => go('second')}><span class="l">Create second cue</span><span class="n">store cue {cueNum(Math.floor(ask.number) + 1)}</span></button>
      {/if}
      <button type="button" class="tile" onclick={() => go('merge')}><span class="l">Merge</span><span class="n">{ask.kind === 'cue' && ask.second ? `into cue ${cueNum(ask.number)}` : 'add the programmer'}</span></button>
      <button type="button" class="tile" onclick={() => go('overwrite')}><span class="l">Overwrite</span><span class="n">replace what it holds</span></button>
      <button type="button" class="tile" onclick={() => go('remove')}><span class="l">Remove</span><span class="n">take the programmer out</span></button>
      <button type="button" class="tile" onclick={close}><span class="l">Cancel</span><span class="n">store nothing</span></button>
    </div>
    {#if ask.kind === 'cue'}
      <div class="row">
        <button type="button" class="tile opt" class:sel={cueOnly} onclick={() => (cueOnly = !cueOnly)} disabled={!seq?.tracking}>
          <span class="n">CUE ONLY</span><span class="l">{cueOnly ? 'On' : 'Off'}</span></button>
        <button type="button" class="tile opt" class:sel={skipTracked} onclick={() => (skipTracked = !skipTracked)} disabled={!seq?.tracking}>
          <span class="n">SKIP TRACKED</span><span class="l">{skipTracked ? 'On' : 'Off'}</span></button>
        <span class="dim">{!seq?.tracking ? 'Sequence does not track: both options do nothing here.' : skipTracked ? 'Values that already track in from the same source are not stored, so they keep tracking.' : cueOnly ? 'The next cue keeps what it had, so the change does not track on.' : 'Everything in the programmer is stored (MA3).'}</span>
      </div>
      <div class="row filt" aria-label="Store filter">
        <span class="dim fl">Filter</span>
        {#each FEATURE_GROUPS as g}
          <button type="button" class="chip" class:sel={filter.includes(g.kind)} onclick={() => toggle(g.kind)}>{g.name}</button>
        {/each}
        <span class="dim">{filter.length ? 'only these are stored' : 'everything is stored'}</span>
      </div>
    {:else}
      <div class="row">
        {#each SCOPES as s}
          <button type="button" class="tile opt" class:sel={scope === s.v} onclick={() => (scope = s.v)}><span class="n">{s.d}</span><span class="l">{s.l}</span></button>
        {/each}
      </div>
    {/if}
  </div>
{/if}

<style>
  .veil { position: fixed; inset: 0; z-index: 30; background: rgba(0, 0, 0, .35); }
  .pop { position: fixed; z-index: 31; left: 50%; top: 18%; transform: translateX(-50%); width: min(620px, 94vw);
    background: #171717; border: 1px solid #444; box-shadow: 0 12px 40px rgba(0, 0, 0, .7); display: flex; flex-direction: column; font-size: 12px; }
  .ph { height: 40px; flex: none; display: flex; align-items: center; gap: 10px; padding: 0 4px 0 12px; background: #202020; border-bottom: 1px solid #333; font-weight: 600; color: #e0e0e0; }
  .ph .dim { font-weight: 400; font-size: 11px; }
  .btn { height: 32px; min-width: 40px; background: #1f1f1f; border: 1px solid #363636; color: #d6d6d6; border-radius: 2px; padding: 0 12px; }
  .modes { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 4px; padding: 8px; }
  .modes.five { grid-template-columns: repeat(5, minmax(0, 1fr)); }
  .modes .tile { height: 64px; }
  .modes .l { font-size: 13px; }
  .row { display: flex; align-items: center; gap: 8px; padding: 0 8px 8px; }
  .opt { height: 50px; width: 140px; flex: none; }
  .opt:disabled { opacity: .4; }
  .filt { flex-wrap: wrap; gap: 4px; }
  .fl { width: 40px; }
  .chip { height: 32px; padding: 0 10px; background: #1f1f1f; border: 1px solid #363636; color: #cfcfcf; border-radius: 2px; font-size: 12px; }
  .chip.sel { background: #3a3417; border-color: #d4b106; color: #ffe066; }
</style>
