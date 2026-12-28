<script lang="ts">
  import { movable } from '../lib/movable';
  // MA3's Store Settings pop-up (hold Store ~1 s, or Menu › Store settings):
  // the defaults every Store starts from. Board A on the thread canvas
  // "Pult: skip tracked values on Store".
  import { storePrefs } from '../lib/storePrefs.svelte';
  import type { StoreDefaults } from '../lib/commandline';
  import Icon from './Icon.svelte';

  const d = $derived(storePrefs.open ? storePrefs.get() : null);
  const close = () => (storePrefs.open = false);
  type Row<K extends keyof StoreDefaults> = { k: K; label: string; note?: string; opts: { v: StoreDefaults[K]; l: string }[] };
  const ROWS: [Row<'ifNotEmpty'>, Row<'cueOnly'>, Row<'shield'>, Row<'skipTracked'>, Row<'presetMode'>] = [
    { k: 'ifNotEmpty', label: 'If not empty', opts: [{ v: 'ask', l: 'Ask' }, { v: 'merge', l: 'Merge' }, { v: 'overwrite', l: 'Overwrite' }, { v: 'remove', l: 'Remove' }, { v: 'release', l: 'Release' }] },
    { k: 'cueOnly', label: 'Cue', opts: [{ v: false, l: 'Tracking' }, { v: true, l: 'Cue Only' }] },
    { k: 'shield', label: 'Shield tracked values', opts: [{ v: 'off', l: 'Off' }, { v: 'up_from_zero', l: '↑0' }, { v: 'above_zero', l: '>0' }] },
    { k: 'skipTracked', label: 'Skip tracked values', note: 'Pult, not in MA3', opts: [{ v: false, l: 'Off' }, { v: true, l: 'On' }] },
    // MA3 Preset Mode: S per fixture, G per fixture type, U every fixture with the attribute.
    { k: 'presetMode', label: 'Preset Mode', opts: [{ v: 'selective', l: 'Selective' }, { v: 'global', l: 'Global' }, { v: 'universal', l: 'Universal' }] },
  ];
  function onKey(e: KeyboardEvent) { if (storePrefs.open && e.key === 'Escape') close(); }
</script>

<svelte:window onkeydown={onKey} />

{#if d}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="veil" onclick={close}></div>
  <div use:movable class="pop" role="dialog" aria-label="Store settings">
    <div class="ph">Store settings <span class="dim">defaults for every Store</span><span style="flex:1"></span>
      <button type="button" class="btn" onclick={() => storePrefs.load()}>Load prefs</button>
      <button type="button" class="btn" onclick={() => storePrefs.save()}>Save prefs</button>
      <button type="button" class="btn" onclick={close} aria-label="Close"><Icon n="close" /></button></div>
    {#each ROWS as r, i}
      {#if i === 1 || i === 4}<div class="sep"></div>{/if}
      <div class="row">
        <span class="lab">{r.label}{#if r.note}<small>{r.note}</small>{/if}</span>
        <div class="seg">
          {#each r.opts as o}
            <button type="button" class="tile" class:sel={d[r.k] === o.v} onclick={() => storePrefs.set(r.k, o.v as never)}><span class="l">{o.l}</span></button>
          {/each}
        </div>
      </div>
    {/each}
    <div class="dim foot">Each Store starts from these. A typed option (/cueonly, /skiptracked, /noskiptracked, /merge, /global …) wins for that one Store. Save prefs keeps them for this screen. Preset Mode: Selective stores per fixture (S), Global per fixture type (G), Universal for every fixture with the attribute (U); the letters show on preset tiles. Skip tracked: values that already track in from the same source (same value or same preset) are not stored, so they keep tracking.</div>
  </div>
{/if}

<style>
  .veil { position: fixed; inset: 0; z-index: 30; background: rgba(0, 0, 0, .35); }
  .pop { position: fixed; z-index: 31; left: 50%; top: 14%; transform: translateX(-50%); width: min(620px, 96vw); max-height: 84vh; overflow: auto;
    background: #171717; border: 1px solid #444; box-shadow: 0 12px 40px rgba(0, 0, 0, .7); display: flex; flex-direction: column; font-size: 12px; }
  .ph { position: sticky; top: 0; z-index: 2; height: 40px; flex: none; display: flex; align-items: center; gap: 6px; padding: 0 4px 0 12px; background: #202020; border-bottom: 1px solid #333; font-weight: 600; color: #e0e0e0; }
  .ph .dim { font-weight: 400; font-size: 11px; }
  .btn { height: 32px; min-width: 40px; background: #1f1f1f; border: 1px solid #363636; color: #d6d6d6; border-radius: 2px; padding: 0 10px; font-size: 11px; }
  .row { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; padding: 6px 10px; }
  .lab { width: 150px; flex: none; color: #a8a8a8; display: flex; flex-direction: column; }
  .lab small { font-size: 10px; color: #8f8f8f; }
  .seg { display: flex; flex-wrap: wrap; gap: 3px; }
  .seg .tile { height: 44px; width: 84px; justify-content: center; }
  .seg .l { font-size: 13px; }
  .sep { height: 1px; background: #2b2b2b; margin: 2px 10px; }
  .foot { padding: 4px 10px 10px; font-size: 11px; line-height: 1.45; }
  @media (max-width: 520px) { .lab { width: 100%; } }
</style>
