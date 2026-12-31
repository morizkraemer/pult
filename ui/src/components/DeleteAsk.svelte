<script lang="ts">
  // The pop-up can open on the pointerdown of an executor key (Store, tap):
  // that press's click must not land on the veil and close it again, so the
  // veil only closes on a press that started on it (as LabelPopup does).
  let veilDown = false;
  // MA3 asks before a Delete changes the stage output: deleting a sequence
  // that sits on an executor or is running. Delete re-runs the line with
  // /force; /NoConfirmation (or /force) typed on the line skips this.
  import { clearCloses } from '../lib/popups.svelte';
  import { ui } from '../lib/ui.svelte';
  import Icon from './Icon.svelte';

  const ask = $derived(ui.deleteAsk);
  const title = $derived(ask ? (ask.sequences.length === 1 ? `Delete Sequence ${ask.sequences[0].id}` : `Delete ${ask.sequences.length} sequences`) : '');
  function why(s: { executors: string[]; running: boolean }) {
    const on = s.executors.length ? `on executor${s.executors.length > 1 ? 's' : ''} ${s.executors.join(', ')}` : '';
    return [on, s.running ? 'running' : ''].filter(Boolean).join(' · ');
  }
  function onKey(e: KeyboardEvent) {
    if (ask && e.key === 'Escape') ui.deleteWith(false);
  }
  clearCloses(() => !!ask, () => void ui.deleteWith(false), true);
</script>

<svelte:window onkeydown={onKey} />

{#if ask}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="veil" onpointerdown={() => (veilDown = true)} onclick={() => { if (veilDown) ui.deleteWith(false); veilDown = false; }}></div>
  <div class="pop" role="dialog" aria-label={title}>
    <div class="ph">{title}
      <span class="dim">changes the stage output</span>
      <span style="flex:1"></span><button type="button" class="btn" onclick={() => ui.deleteWith(false)} aria-label="Close"><Icon n="close" /></button></div>
    <div class="list">
      {#each ask.sequences as s (s.id)}
        <div class="row"><span class="n">{s.id}</span><span class="nm">{s.name || `Sequence ${s.id}`}</span><span class="why" class:run={s.running}>{why(s)}</span></div>
      {/each}
    </div>
    <div class="dim note">Deleting takes {ask.sequences.length === 1 ? 'it' : 'them'} off {ask.sequences.some((s) => s.executors.length) ? 'the executors' : 'stage'}{ask.sequences.some((s) => s.running) ? ' and stops the running playback' : ''}. Oops brings {ask.sequences.length === 1 ? 'it' : 'them'} back.</div>
    <div class="modes">
      <button type="button" class="tile del" onclick={() => ui.deleteWith(true)}><span class="l">Delete</span><span class="n">change the output</span></button>
      <button type="button" class="tile" onclick={() => ui.deleteWith(false)}><span class="l">Cancel</span><span class="n">delete nothing</span></button>
    </div>
    <div class="dim line">{ask.text}</div>
  </div>
{/if}

<style>
  .veil { position: fixed; inset: 0; z-index: 30; background: rgba(0, 0, 0, .35); }
  .pop { position: fixed; z-index: 31; left: 50%; top: 18%; transform: translateX(-50%); width: min(480px, 94vw);
    background: #171717; border: 1px solid #444; box-shadow: 0 12px 40px rgba(0, 0, 0, .7); display: flex; flex-direction: column; font-size: 12px; }
  .ph { height: 40px; flex: none; display: flex; align-items: center; gap: 10px; padding: 0 4px 0 12px; background: #202020; border-bottom: 1px solid #333; font-weight: 600; color: #e0e0e0; }
  .ph .dim { font-weight: 400; font-size: 11px; }
  .btn { height: 32px; min-width: 40px; background: #1f1f1f; border: 1px solid #363636; color: #d6d6d6; border-radius: 2px; padding: 0 12px; }
  .list { display: flex; flex-direction: column; padding: 8px 8px 0; gap: 2px; max-height: 40vh; overflow: auto; }
  .row { display: flex; align-items: center; gap: 10px; height: 32px; padding: 0 10px; background: #1d1d1d; border: 1px solid #2c2c2c; }
  .row .n { width: 28px; color: #9a9a9a; font-variant-numeric: tabular-nums; }
  .row .nm { flex: 1; color: #e0e0e0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .row .why { color: #b0b0b0; font-size: 11px; }
  .row .why.run { color: #7fd27f; }
  .note { padding: 8px 12px 0; font-size: 11px; }
  .modes { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 4px; padding: 8px; }
  .modes .tile { height: 64px; }
  .modes .l { font-size: 13px; }
  .modes .del { border-color: #7a2a2a; }
  .modes .del .l { color: #ff8a80; }
  .line { padding: 0 12px 10px; font-family: ui-monospace, monospace; font-size: 11px; }
</style>
