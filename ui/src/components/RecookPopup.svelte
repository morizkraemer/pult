<script lang="ts">
  // A group or preset change left cues out of date (MA3 would need a
  // re-Cook). Pult asks: Update all, Choose which, or Keep them as stored.
  import { clearCloses } from '../lib/popups.svelte';
  import { engine } from '../lib/engine.svelte';
  import { recook, why, cueKey } from '../lib/recook.svelte';
  import { cueNum } from '../lib/execDisplay';
  import Icon from './Icon.svelte';

  $effect(() => { void engine.snap?.stale_cues; recook.check(); });
  const ask = $derived(recook.ask);
  const show = $derived(engine.show);
  const seqName = (id: number) => show?.sequences.find((s) => s.id === id)?.name ?? '';
  const cueName = (s: number, n: number) => show?.sequences.find((q) => q.id === s)?.cues.find((c) => c.number === n)?.name ?? '';
  function toggle(k: string) {
    recook.chosen = recook.chosen.includes(k) ? recook.chosen.filter((x) => x !== k) : [...recook.chosen, k];
  }
  function onKey(e: KeyboardEvent) {
    if (ask && e.key === 'Escape') recook.answer('keep');
  }
  clearCloses(() => !!ask, () => void recook.answer('keep'), true);
</script>

<svelte:window onkeydown={onKey} />

{#if ask}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="veil"></div>
  <div class="pop" role="dialog" aria-label="Update cues">
    <div class="ph">Update cues?
      <span class="dim">{why(show, ask)}</span></div>
    <div class="dim line">{ask.length} cue{ask.length === 1 ? '' : 's'} still play{ask.length === 1 ? 's' : ''} what {ask.length === 1 ? 'it was' : 'they were'} stored with. Update {ask.length === 1 ? 'it' : 'them'} to follow the change?</div>
    <div class="list" class:choosing={recook.choosing}>
      {#each ask as c (cueKey(c.sequence, c.number))}
        {@const k = cueKey(c.sequence, c.number)}
        {@const on = recook.chosen.includes(k)}
        <button type="button" class="row" class:on={recook.choosing && on} disabled={!recook.choosing} onclick={() => toggle(k)}>
          {#if recook.choosing}<span class="box">{#if on}<Icon n="check" />{/if}</span>{/if}
          <span class="sq">{c.sequence} {seqName(c.sequence)}</span>
          <span class="cu">Cue {cueNum(c.number)}&nbsp;<span class="dim">{cueName(c.sequence, c.number)}</span></span>
          <span class="ln dim">line{c.lines.length === 1 ? '' : 's'} {c.lines.map((i) => i + 1).join(', ')}</span>
          <span class="rs">{c.reasons.map((r) => ({ fixtures: 'fixtures', grid: 'grid', preset_keys: 'attributes' })[r]).join(' + ')}</span>
        </button>
      {/each}
    </div>
    <div class="modes">
      {#if recook.choosing}
        <button type="button" class="tile" disabled={!recook.chosen.length} onclick={() => recook.answer('chosen')}><span class="l">Update {recook.chosen.length}</span><span class="n">the ticked cues follow</span></button>
        <button type="button" class="tile" onclick={() => (recook.chosen = recook.chosen.length ? [] : ask.map((c) => cueKey(c.sequence, c.number)))}><span class="l">{recook.chosen.length ? 'None' : 'All'}</span><span class="n">tick {recook.chosen.length ? 'none' : 'all'}</span></button>
      {:else}
        <button type="button" class="tile" onclick={() => recook.answer('all')}><span class="l">Update all</span><span class="n">every cue follows the change</span></button>
        <button type="button" class="tile" onclick={() => (recook.choosing = true)}><span class="l">Choose…</span><span class="n">pick which cues follow</span></button>
      {/if}
      <button type="button" class="tile" onclick={() => recook.answer('keep')}><span class="l">Keep</span><span class="n">cues stay as stored, marked out of date</span></button>
    </div>
  </div>
{/if}

<style>
  .veil { position: fixed; inset: 0; z-index: 30; background: rgba(0, 0, 0, .35); }
  .pop { position: fixed; z-index: 31; left: 50%; top: 14%; transform: translateX(-50%); width: min(560px, 94vw);
    background: #171717; border: 1px solid #444; box-shadow: 0 12px 40px rgba(0, 0, 0, .7); display: flex; flex-direction: column; font-size: 12px; }
  .ph { height: 40px; flex: none; display: flex; align-items: center; gap: 10px; padding: 0 12px; background: #202020; border-bottom: 1px solid #333; font-weight: 600; color: #e0e0e0; }
  .ph .dim { font-weight: 400; font-size: 11px; color: #e0b050; }
  .line { padding: 10px 12px 6px; font-size: 12px; }
  .list { display: flex; flex-direction: column; gap: 2px; padding: 4px 8px; max-height: 40vh; overflow: auto; }
  .row { display: grid; grid-template-columns: auto 1.2fr 1.6fr 1fr auto; gap: 10px; align-items: center; height: 36px; padding: 0 10px;
    background: #202020; border: 1px solid #2c2c2c; color: #d6d6d6; text-align: left; font-size: 12px; }
  .list:not(.choosing) .row { grid-template-columns: 1.2fr 1.6fr 1fr auto; }
  .row:disabled { opacity: 1; cursor: default; }
  .row.on { border-color: #b08a2a; background: #2a2415; }
  .box { width: 18px; height: 18px; border: 1px solid #555; display: grid; place-items: center; color: #ffd27a; font-size: 12px; }
  .sq { color: #bbb; }
  .rs { font: 10px var(--mono, monospace); color: #e0b050; text-transform: uppercase; letter-spacing: .5px; }
  .modes { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 4px; padding: 8px; }
  .modes .tile { height: 64px; }
  .modes .l { font-size: 13px; }
</style>
