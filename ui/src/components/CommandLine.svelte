<script lang="ts">
  import { tick } from 'svelte';
  import { ui } from '../lib/ui.svelte';
  import { device } from '../lib/device.svelte';
  import { keyboard } from '../lib/keyboard.svelte';
  import { focus } from '../lib/focus.svelte';
  import { keysPopup } from '../lib/keysPopup.svelte';
  import { shortcuts, keyText, doesText } from '../lib/shortcuts.svelte';
  import { screens } from '../lib/screen.svelte';
  import { holdAction } from '../lib/swipey.svelte';
  import CmdKey from './CmdKey.svelte';
  let input = $state<HTMLInputElement>()!;
  let hist = -1;
  let vw = $state(1440);
  // On a touchscreen the on-screen command keys do the typing, so tapping the
  // line must not bring up the OS keyboard over half the desk. A hardware
  // keyboard still types. ABC docks Pult's screen keyboard under the desk
  // (canvas board B4); it stays while objects are tapped, until ABC again.
  // With the screen keyboard set to hidden, ABC opens the OS keyboard instead.
  let osKeyboard = $state(false);
  const pult = $derived(keyboard.target === input && keyboard.docked);
  const mode = $derived(device.touch && !osKeyboard ? 'none' : 'text');
  function abc() {
    if (pult) { keyboard.detach(input); return; }
    if (keyboard.mode !== 'hidden') {
      keyboard.attach(input, { dock: true, onEnter: () => { hist = -1; ui.run(); }, onClose: () => keyboard.detach(input) });
      return;
    }
    osKeyboard = !osKeyboard;
    if (osKeyboard) tick().then(() => input.focus());
    else input.blur();
  }

  function key(e: KeyboardEvent) {
    if (e.key === 'Enter') { hist = -1; ui.run(); }
    else if (e.key === 'Escape') { ui.line = ''; hist = -1; }
    else if (e.key === 'ArrowUp' && ui.history.length) { hist = Math.min(hist + 1, ui.history.length - 1); ui.line = ui.history[hist]; }
    else if (e.key === 'ArrowDown') { hist = Math.max(hist - 1, -1); ui.line = hist < 0 ? '' : ui.history[hist]; }
    else return;
    e.preventDefault();
  }

  const hint = $derived(shortcuts.list.map((s) => `${keyText(s.key)} ${doesText(s.does)}`).join(' · '));

  // Typing anywhere goes to the command line, like a console keyboard.
  $effect(() => {
    const grab = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement;
      if (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || e.ctrlKey || e.metaKey || e.altKey) return;
      if (e.key.length === 1 || e.key === 'Enter') input.focus();
    };
    window.addEventListener('keydown', grab);
    return () => window.removeEventListener('keydown', grab);
  });
</script>

<!-- A phone has no PC keyboard to make shortcuts of and no room: ShCuts hides (F10 still works). -->
<svelte:window bind:innerWidth={vw} />
<div class="cl" data-cmdline-bar>
  <label for="cmdline" class="m dim">Pult&gt;</label>
  <input id="cmdline" class="m" bind:this={input} bind:value={ui.line} onkeydown={key} onblur={() => (osKeyboard = false)} inputmode={mode} data-osk="off" autocomplete="off" spellcheck="false"
    placeholder={shortcuts.on ? `Shortcuts: ${hint} · numbers, Enter, Backspace type · Shift+letter types` : 'Fixture 1 Thru 4 At 50, Group 2 At Preset 3, Store Cue 5 …'} />
  <span class="m echo {ui.echo.error ? 'err' : 'dim'}">{ui.echo.text}</span>
  {#if focus.cur}
    <!-- What a browse encoder turns (calculator canvas, board D); tap to let go. -->
    <button type="button" class="foc m" title="The browse encoder turns this. Tap to let go." onclick={() => focus.clear()}>◎ {focus.cur.label} · {focus.cur.text()}</button>
  {/if}
  <!-- MA3 ShCuts (F10): the PC keyboard's letters press command keys. Yellow = on,
       red = on but standing aside while a name pop-up / calculator / other field takes typing. -->
  {#if !(device.touch && vw < 700)}
  <button type="button" class="abc sc" class:on={shortcuts.on && !shortcuts.suspended} class:sus={shortcuts.suspended}
    onpointerdown={(e) => e.preventDefault()} onclick={() => shortcuts.toggle()} use:holdAction={() => (screens.menu = 'shortcuts')} aria-pressed={shortcuts.on}
    title={shortcuts.suspended ? 'Keyboard shortcuts paused while typing elsewhere (F10)' : shortcuts.on ? `Keyboard shortcuts on: ${hint} (F10, right-click or hold to edit)` : 'Keyboard shortcuts off: the keyboard types commands (F10, right-click or hold to edit)'}>ShCuts</button>
  {/if}
  <!-- Clear shortcut (Moriz, 10 Dec): the Clear key itself, MA3's three steps, lit when there is something to clear. -->
  <span class="clr"><CmdKey l="Clear" /></span>
  <!-- The command section as a pop-up (Command keys window's keys). -->
  <button type="button" class="abc" class:on={keysPopup.open} onpointerdown={(e) => e.preventDefault()} onclick={() => keysPopup.toggle()}
    aria-label="Show the command keys" title="Command keys pop-up">Keys</button>
  {#if device.touch}
    <button type="button" class="abc" class:on={osKeyboard || pult} onpointerdown={(e) => e.preventDefault()} onclick={abc}
      aria-label="Show the on-screen keyboard">ABC</button>
  {/if}
</div>

<style>
  .cl { height: 40px; flex: none; display: flex; align-items: center; gap: 10px; padding: 0 10px; background: #101010; border: 1px solid var(--line); }
  input { flex: 1; min-width: 0; background: transparent; border: 0; color: var(--bright); font-size: 15px; caret-color: var(--sel); outline: none !important; }
  input::placeholder { color: #444; }
  label { font-size: 11px; }
  .abc { height: 32px; padding: 0 12px; flex: none; background: var(--tile); border: 1px solid var(--tile-line); border-radius: 2px; font-size: 11px; color: #a8a8a8; }
  .clr { height: 32px; width: 64px; flex: none; display: flex; }
  .clr :global(.k) { width: 100%; font-size: 11px; }
  .abc.sus { border-color: #6b2f2f; color: var(--warn); background: #2a1616; }
  .abc.on { border-color: var(--sel-line); color: var(--sel); background: var(--sel-bg); }
  .foc { height: 30px; flex: none; max-width: 32%; padding: 0 10px; background: var(--sel-bg); border: 1px solid var(--sel); border-radius: 2px;
    color: var(--sel); font-size: 12px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .echo { font-size: 11px; max-width: 45%; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
</style>
