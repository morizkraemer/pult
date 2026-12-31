<script lang="ts">
  import { movable } from '../lib/movable';
  // MA3's Store Settings pop-up (hold Store ~1 s):
  // the defaults every Store starts from. Board A on the thread canvas
  // "Pult: skip tracked values on Store".
  import { storePrefs } from '../lib/storePrefs.svelte';
  import type { StoreDefaults } from '../lib/commandline';
  import SetCell from './SetCell.svelte';
  import Icon from './Icon.svelte';

  const d = $derived(storePrefs.open ? storePrefs.get() : null);
  const close = () => (storePrefs.open = false);
  type Opts<K extends keyof StoreDefaults> = { v: StoreDefaults[K]; l: string }[];
  // MA3's names. Preset Mode: S per fixture, G per fixture type, U every fixture with the attribute.
  const SOURCE: Opts<'source'> = [{ v: 'programmer', l: 'Programmer' }, { v: 'output', l: 'Output' }];
  const NOT_EMPTY: Opts<'ifNotEmpty'> = [{ v: 'ask', l: 'Ask' }, { v: 'merge', l: 'Merge' }, { v: 'overwrite', l: 'Overwrite' }, { v: 'remove', l: 'Remove' }, { v: 'release', l: 'Release' }];
  const SHIELD: Opts<'shield'> = [{ v: 'off', l: 'Off' }, { v: 'up_from_zero', l: '↑0' }, { v: 'above_zero', l: '>0' }];
  const MODE: Opts<'presetMode'> = [{ v: 'selective', l: 'Selective' }, { v: 'global', l: 'Global' }, { v: 'universal', l: 'Universal' }];
  function pick<K extends keyof StoreDefaults>(k: K, list: Opts<K>) {
    const now = d?.[k] ?? list[0].v;
    return { value: list.find((o) => o.v === now)?.l, opts: list.map((o) => ({ label: o.l, on: o.v === now, run: () => storePrefs.set(k, o.v) })) };
  }
  function onKey(e: KeyboardEvent) { if (storePrefs.open && e.key === 'Escape') close(); }
</script>

<svelte:window onkeydown={onKey} />

{#if d}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="veil" onclick={close}></div>
  <div use:movable class="pop" role="dialog" aria-label="Store settings">
    <div class="ph">Store settings<span style="flex:1"></span>
      <button type="button" class="btn" onclick={() => storePrefs.load()}>Load prefs</button>
      <button type="button" class="btn" onclick={() => storePrefs.save()}>Save prefs</button>
      <button type="button" class="btn" onclick={close} aria-label="Close"><Icon n="close" /></button></div>
    <div class="g">
      <SetCell name="Source" {...pick('source', SOURCE)} hint="Programmer: what you set. Output: what the lamps show now, of the selected fixtures, or of all when none are selected." />
      <SetCell name="If not empty" {...pick('ifNotEmpty', NOT_EMPTY)} />
      <SetCell name="MAtricks" on={d.matricks !== false} toggle={() => storePrefs.set('matricks', d.matricks === false)} hint="A preset keeps the MAtricks it was made with" />
      <SetCell name="Preset Mode" {...pick('presetMode', MODE)} hint="Selective: per fixture. Global: per fixture type. Universal: every fixture with the attribute." />
      <SetCell name="Cue Only" on={d.cueOnly} toggle={() => storePrefs.set('cueOnly', !d.cueOnly)} />
      <div class="w2"><SetCell name="Shield tracked values" {...pick('shield', SHIELD)} /></div>
      <SetCell name="Skip tracked values" on={d.skipTracked} toggle={() => storePrefs.set('skipTracked', !d.skipTracked)} hint="Values that already track in from the same source are not stored. Pult only, not in MA3." />
    </div>
    <div class="foot">{d.source === 'output' ? 'Output stores what the lamps show now: the selected fixtures, or all when none are selected.' : 'Every Store starts from these. A typed option like /merge wins for that one Store.'}</div>
  </div>
{/if}

<style>
  .veil { position: fixed; inset: 0; z-index: 39; background: rgba(0, 0, 0, .35); }
  .pop { position: fixed; z-index: 40; left: 50%; top: 14%; transform: translateX(-50%); width: min(720px, 96vw); max-height: 84vh; overflow: auto;
    background: #171717; border: 1px solid #444; box-shadow: 0 12px 40px rgba(0, 0, 0, .7); display: flex; flex-direction: column; font-size: 12px; }
  .ph { position: sticky; top: 0; z-index: 2; height: 48px; flex: none; display: flex; align-items: stretch; gap: 2px; padding: 0 0 0 14px; line-height: 48px; font-size: 15px; background: #202020; border-bottom: 1px solid #333; font-weight: 600; color: #e0e0e0; }
  .btn { min-width: 48px; background: #2a2a2a; border: 0; color: #e0e0e0; padding: 0 14px; font: inherit; font-size: 13px; font-weight: 600; display: flex; align-items: center; justify-content: center; }
  .g { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); grid-auto-rows: 64px; gap: 2px; background: #000; padding: 2px 0; }
  .w2 { grid-column: span 2; }
  .foot { min-height: 48px; padding: 8px 14px; font-size: 13px; line-height: 1.4; color: #b8b8b8; }
  @media (max-width: 520px) { .g { grid-template-columns: 1fr 1fr; } }
</style>
