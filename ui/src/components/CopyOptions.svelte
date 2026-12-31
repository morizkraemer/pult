<script lang="ts">
  // The pop-up can open on the pointerdown of an executor key (Store, tap):
  // that press's click must not land on the veil and close it again, so the
  // veil only closes on a press that started on it (as LabelPopup does).
  let veilDown = false;
  // MA3 asks before Copy writes into a pool slot that holds something:
  // Merge (add the source to it) or Overwrite (replace it). A Move onto
  // an executor that holds something asks to swap the two.
  import { clearCloses } from '../lib/popups.svelte';
  import { ui } from '../lib/ui.svelte';
  import type { CopyOption } from '../lib/commandline';
  import Icon from './Icon.svelte';

  const ask = $derived(ui.copyAsk);
  const LABEL: Record<CopyOption, { l: string; n: string }> = {
    merge: { l: 'Merge', n: 'add it to what is there' },
    overwrite: { l: 'Overwrite', n: 'replace what is there' },
    swap: { l: 'Swap', n: 'the two change places' },
  };
  function onKey(e: KeyboardEvent) {
    if (ask && e.key === 'Escape') ui.copyWith(null);
  }
  clearCloses(() => !!ask, () => void ui.copyWith(null), true);
</script>

<svelte:window onkeydown={onKey} />

{#if ask}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="veil" onpointerdown={() => (veilDown = true)} onclick={() => { if (veilDown) ui.copyWith(null); veilDown = false; }}></div>
  <div class="pop" role="dialog" aria-label="{ask.verb} options">
    <div class="ph">{ask.verb} options
      <span class="dim">{ask.target} is not empty</span>
      <span style="flex:1"></span><button type="button" class="btn" onclick={() => ui.copyWith(null)} aria-label="Close"><Icon n="close" /></button></div>
    <div class="modes" style="grid-template-columns:repeat({ask.options.length + 1},minmax(0,1fr))">
      {#each ask.options as o}
        <button type="button" class="tile" onclick={() => ui.copyWith(o)}><span class="l">{LABEL[o].l}</span><span class="n">{LABEL[o].n}</span></button>
      {/each}
      <button type="button" class="tile" onclick={() => ui.copyWith(null)}><span class="l">Cancel</span><span class="n">{ask.verb.toLowerCase()} nothing</span></button>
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
  .modes { display: grid; gap: 4px; padding: 8px; }
  .modes .tile { height: 64px; }
  .modes .l { font-size: 13px; }
  .line { padding: 0 12px 10px; font-family: ui-monospace, monospace; font-size: 11px; }
</style>
