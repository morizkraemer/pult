<script lang="ts">
  // The Label pop-up (canvas "Label pop-up + screen keyboard"): name field
  // with the old name selected, OK, Cancel, Clear and the keyboard key.
  // Full keyboard docks along the bottom of the screen, Compact sits in the
  // pop-up (docked too on a phone), Hidden types with a hardware keyboard.
  import { onDestroy, tick } from 'svelte';
  import { swipey } from '../lib/swipey.svelte';
  import { keyboard } from '../lib/keyboard.svelte';
  import { device } from '../lib/device.svelte';
  import ScreenKeyboard from './ScreenKeyboard.svelte';

  const l = $derived(swipey.labelling!);
  let input = $state<HTMLInputElement>();
  let form = $state<HTMLFormElement>();
  let vw = $state(typeof innerWidth === 'number' ? innerWidth : 1440);

  const mode = $derived(keyboard.mode);
  const phone = $derived(vw < 600);
  const inPop = $derived(mode === 'compact' && !phone);
  const dock = $derived(mode === 'full' || (mode === 'compact' && phone));
  const width = $derived(mode === 'full' ? 640 : mode === 'compact' ? 560 : 440);

  const cancel = () => (swipey.labelling = null);
  const ok = () => void swipey.doLabel();

  $effect(() => {
    const el = input;
    if (!el) return;
    keyboard.attach(el, { dock, onEnter: ok, onClose: () => {} });
  });
  // Old name selected, so typing replaces it (MA3).
  tick().then(() => { input?.focus(); input?.select(); keyboard.autoShift(); });
  onDestroy(() => keyboard.detach(input));

  // The name field keeps the cursor while the pop-up is open. A pop-up
  // opened on a press (Label, then an executor key or pad) is followed by
  // that press's own mousedown, which would move the focus to the key.
  function keep() {
    setTimeout(() => {
      const a = document.activeElement;
      if (!input?.isConnected || a === input || (a && a !== document.body && form?.contains(a))) return;
      input.focus();
    }, 0);
  }
  // The veil closes the pop-up only on a tap that started on it: the release
  // of the press that opened the pop-up lands on the veil too (touch).
  let veilDown = false;

  function toggle() {
    keyboard.mode = mode === 'hidden' ? keyboard.shown : 'hidden';
    input?.focus();
  }
  function clear() { keyboard.target = input ?? null; keyboard.clear(); input?.focus(); }
</script>

<svelte:window bind:innerWidth={vw} />

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="veil" onpointerdown={() => (veilDown = true)} onmousedown={(e) => e.preventDefault()}
  onclick={() => { if (veilDown) cancel(); veilDown = false; }}></div>
<form bind:this={form} class="pop" class:top={dock} style="width: min({width}px, 96vw)" aria-label="Label {l.target.words}"
  onsubmit={(e) => { e.preventDefault(); ok(); }}>
  <div class="pt"><b>Label {l.target.words}</b>
    <button type="button" class="x" aria-label="Cancel" onclick={cancel}>✕</button></div>
  <div class="body">
    <input bind:this={input} type="text" bind:value={l.name} aria-label="Name" data-osk="off" autocomplete="off" spellcheck="false" onblur={keep}
      inputmode={device.touch && mode !== 'hidden' ? 'none' : 'text'}
      onkeydown={(e) => { if (e.key === 'Escape') { e.preventDefault(); cancel(); } }} />
    <button type="submit" class="btn ok">OK</button>
    {#if !phone}
      <div class="left"><button type="button" class="btn" onclick={cancel}>Cancel</button>
        <button type="button" class="btn" onpointerdown={(e) => e.preventDefault()} onclick={clear}>Clear</button></div>
    {:else}<span></span>{/if}
    <button type="button" class="btn kbt" class:on={mode !== 'hidden'} onpointerdown={(e) => e.preventDefault()} onclick={toggle}
      aria-label={mode === 'hidden' ? 'Show the screen keyboard' : 'Hide the screen keyboard'} aria-pressed={mode !== 'hidden'}>
      <svg width="22" height="14" viewBox="0 0 22 14" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true">
        <rect x="0.7" y="0.7" width="20.6" height="12.6" rx="2"></rect>
        <path d="M4 4.5h1.5M8 4.5h1.5M12.5 4.5h1.5M16.5 4.5h1.5M4 7.2h1.5M8 7.2h1.5M12.5 7.2h1.5M16.5 7.2h1.5M6.5 10h9"></path>
      </svg><span class="ar">{mode === 'hidden' ? '▴' : '▾'}</span></button>
  </div>
  {#if inPop}<div class="kbin"><ScreenKeyboard size="compact" /></div>{/if}
</form>
{#if dock}
  <div class="dock" class:full={mode === 'full'}><ScreenKeyboard size={mode === 'full' ? 'full' : 'compact'} /></div>
{/if}

<style>
  .veil { position: fixed; inset: 0; z-index: 30; background: rgba(0, 0, 0, .45); }
  .pop { position: fixed; z-index: 31; left: 50%; top: 14%; transform: translateX(-50%); background: #171717; border: 1px solid #5a5a5a;
    box-shadow: 0 10px 40px rgba(0, 0, 0, .8); display: flex; flex-direction: column; font-size: 12px; box-sizing: border-box; }
  .pop.top { top: 56px; }
  .pt { height: 32px; flex: none; display: flex; align-items: center; gap: 8px; padding-left: 10px; background: #232323; border-bottom: 1px solid #3a3a3a;
    color: #d6d6d6; white-space: nowrap; overflow: hidden; }
  .pt .x { margin-left: auto; width: 40px; height: 31px; border: 0; border-left: 1px solid #3a3a3a; background: #2a2a2a; color: #d6d6d6; font: inherit; }
  .body { display: grid; grid-template-columns: minmax(0, 1fr) 96px; gap: 6px; padding: 8px; }
  input { height: 40px; box-sizing: border-box; min-width: 0; background: #0b0b0b; border: 1px solid var(--sel); color: #f2f2f2; border-radius: 2px;
    font-family: var(--mono, ui-monospace, monospace); font-size: 18px; padding: 0 10px; user-select: text; outline: none; }
  input::selection { background: #5a4a14; color: #fff; }
  .left { display: flex; gap: 6px; }
  .btn { height: 40px; min-width: 40px; background: #1f1f1f; border: 1px solid #363636; color: #d6d6d6; border-radius: 2px; padding: 0 12px; font: inherit; font-size: 12px; }
  .btn.ok { background: #3a3212; border-color: var(--sel); color: #f0d77a; font-weight: 600; }
  .btn.on { border-color: var(--sel); color: var(--sel); background: var(--sel-bg); }
  .kbt { display: flex; align-items: center; justify-content: center; gap: 6px; padding: 0; }
  .kbt svg { display: block; }
  .ar { font-size: 10px; }
  .kbin { height: 220px; border-top: 1px solid #3a3a3a; }
  .dock { position: fixed; z-index: 32; left: 0; right: 0; bottom: 0; height: min(250px, 42vh); border-top: 1px solid #3a3a3a; }
  .dock.full { height: min(330px, 42vh); }
</style>
