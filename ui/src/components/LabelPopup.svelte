<script lang="ts">
  // The Label pop-up (canvas "Label pop-up + screen keyboard"): name field
  // with the old name selected, OK, Cancel, Clear and the keyboard key.
  // Full keyboard is the shared floating one (KeyboardDock), Compact sits in the
  // pop-up (floating too on a phone), Hidden types with a hardware keyboard.
  import { clearCloses } from '../lib/popups.svelte';
  import { onDestroy, tick } from 'svelte';
  import { swipey } from '../lib/swipey.svelte';
  import { keyboard } from '../lib/keyboard.svelte';
  import { device } from '../lib/device.svelte';
  import ScreenKeyboard from './ScreenKeyboard.svelte';
  import Icon from './Icon.svelte';

  const l = $derived(swipey.labelling!);
  let input = $state<HTMLInputElement>();
  let form = $state<HTMLFormElement>();
  let vw = $state(typeof innerWidth === 'number' ? innerWidth : 1440);

  const mode = $derived(keyboard.mode);
  const phone = $derived(vw < 600);
  // ✕ on the floating keyboard: away until the keyboard key or a tap in the field.
  let closed = $state(false);
  const up = $derived(mode !== 'hidden' && !closed);
  const inPop = $derived(mode === 'compact' && !phone);
  const dock = $derived(up && (mode === 'full' || phone));
  const width = $derived(mode === 'full' ? 640 : mode === 'compact' ? 560 : 440);

  const cancel = () => (swipey.labelling = null);
  const ok = () => void swipey.doLabel();

  $effect(() => {
    const el = input;
    if (!el || closed) return;
    keyboard.attach(el, { dock, onEnter: ok, onClose: () => (closed = true) });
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
    if (closed) closed = false;
    else keyboard.mode = mode === 'hidden' ? keyboard.shown : 'hidden';
    input?.focus();
  }
  function clear() { keyboard.target = input ?? null; keyboard.clear(); input?.focus(); }
  clearCloses(() => true, cancel, true);
</script>

<svelte:window bind:innerWidth={vw} />

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="veil" onpointerdown={() => (veilDown = true)} onmousedown={(e) => e.preventDefault()}
  onclick={() => { if (veilDown) cancel(); veilDown = false; }}></div>
<form bind:this={form} class="pop" class:top={dock} style="width: min({width}px, 96vw)" aria-label="Label {l.target.words}"
  onsubmit={(e) => { e.preventDefault(); ok(); }}>
  <div class="pt"><b>Label {l.target.words}</b>
    <button type="button" class="x" aria-label="Cancel" onclick={cancel}><Icon n="close" /></button></div>
  <div class="body">
    <input bind:this={input} type="text" bind:value={l.name} aria-label="Name" data-osk="off" autocomplete="off" spellcheck="false" onblur={keep} onpointerdown={() => (closed = false)}
      inputmode={device.touch && mode !== 'hidden' ? 'none' : 'text'}
      onkeydown={(e) => { if (e.key === 'Escape') { e.preventDefault(); cancel(); } }} />
    <button type="submit" class="btn ok">OK</button>
    {#if !phone}
      <div class="left"><button type="button" class="btn" onclick={cancel}>Cancel</button>
        <button type="button" class="btn" onpointerdown={(e) => e.preventDefault()} onclick={clear}>Clear</button></div>
    {:else}<span></span>{/if}
    <button type="button" class="btn kbt" class:on={up} onpointerdown={(e) => e.preventDefault()} onclick={toggle}
      aria-label={up ? 'Hide the screen keyboard' : 'Show the screen keyboard'} aria-pressed={up}>
      <Icon n="keyboard" size={20} /><span class="ar"><Icon n={up ? 'down' : 'up'} /></span></button>
  </div>
  {#if inPop}<div class="kbin"><ScreenKeyboard size="compact" /></div>{/if}
</form>

<style>
  .veil { position: fixed; inset: 0; z-index: 30; background: rgba(0, 0, 0, .45); }
  .pop { position: fixed; z-index: 31; left: 50%; top: 14%; transform: translateX(-50%); background: #171717; border: 1px solid #5a5a5a;
    box-shadow: 0 10px 40px rgba(0, 0, 0, .8); display: flex; flex-direction: column; font-size: 12px; box-sizing: border-box; }
  .pop.top { top: 56px; }
  .pt { height: 32px; flex: none; display: flex; align-items: center; gap: 8px; padding-left: 10px; background: #232323; border-bottom: 1px solid #3a3a3a;
    color: #d6d6d6; white-space: nowrap; overflow: hidden; }
  .pt b { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .pt .x { margin-left: auto; flex: none; width: 40px; height: 31px; border: 0; border-left: 1px solid #3a3a3a; background: #2a2a2a; color: #d6d6d6; font: inherit; }
  .body { display: grid; grid-template-columns: minmax(0, 1fr) 96px; gap: 6px; padding: 8px; }
  input { height: 40px; box-sizing: border-box; min-width: 0; background: #0b0b0b; border: 1px solid var(--sel); color: #f2f2f2; border-radius: 2px;
    font-family: var(--mono, ui-monospace, monospace); font-size: 18px; padding: 0 10px; user-select: text; outline: none; }
  input::selection { background: #5a4a14; color: #fff; }
  .left { display: flex; gap: 6px; }
  .btn { height: 40px; min-width: 40px; background: #1f1f1f; border: 1px solid #363636; color: #d6d6d6; border-radius: 2px; padding: 0 12px; font: inherit; font-size: 12px; }
  .btn.ok { background: #3a3212; border-color: var(--sel); color: #f0d77a; font-weight: 600; }
  .btn.on { border-color: var(--sel); color: var(--sel); background: var(--sel-bg); }
  .kbt { display: flex; align-items: center; justify-content: center; gap: 6px; padding: 0; }
  .ar { font-size: 10px; }
  .kbin { height: 220px; border-top: 1px solid #3a3a3a; }
</style>
