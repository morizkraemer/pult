<script lang="ts">
  import Icon from './Icon.svelte';
  // The screen keyboard's keys (canvas board A full, B1 compact). Keys never
  // take the focus, so the text field keeps its cursor and selection.
  import { keyboard, keyboardPressed } from '../lib/keyboard.svelte';
  import { keyRows, rowUnits, type Key } from '../lib/keyLayout';

  let { size }: { size: 'full' | 'compact' } = $props();

  const rows = $derived(keyRows(size, keyboard.layer));

  function run(k: Key) {
    if (k.text !== undefined) { keyboard.type(k.text); return; }
    switch (k.act) {
      case 'space': keyboard.type(' '); break;
      case 'back': keyboard.back(); break;
      case 'del': keyboard.del(); break;
      case 'shift': keyboard.shift = !keyboard.shift; break;
      case 'enter': keyboard.enter(); break;
      case 'left': keyboard.move(-1); break;
      case 'right': keyboard.move(1); break;
      case 'home': keyboard.home(); break;
      case 'end': keyboard.end(); break;
      case 'clear': keyboard.clear(); break;
      case 'size': keyboard.mode = size === 'full' ? 'compact' : 'full'; break;
      case 'accents': case 'symbols': case 'numbers':
        keyboard.layer = keyboard.layer === k.act ? 'abc' : k.act; break;
      case 'abc': keyboard.layer = 'abc'; break;
    }
  }

  // Hold ⌫ to keep deleting, as on a phone.
  let repeat: ReturnType<typeof setTimeout> | null = null;
  let repeated = false;
  function down(e: PointerEvent, k: Key) {
    e.preventDefault();
    repeated = false;
    if (k.act !== 'back' && k.act !== 'del') return;
    const step = () => { repeated = true; run(k); repeat = setTimeout(step, 60); };
    repeat = setTimeout(step, 450);
  }
  function up() { if (repeat) clearTimeout(repeat); repeat = null; }
  function click(k: Key) {
    if (!repeated) run(k);
    repeated = false;
    // A tap on touch can still take the focus to the key: the field keeps it.
    const t = keyboard.target;
    if (t && t.isConnected && document.activeElement !== t) t.focus({ preventScroll: true });
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="kb {size}" role="group" aria-label="Screen keyboard" data-osk-root
  onpointerdowncapture={(e) => { keyboardPressed(); e.preventDefault(); }} onmousedown={(e) => e.preventDefault()}>
  {#each rows as row, r (r)}
    <div class="kr" style="grid-template-columns: repeat({rowUnits(row) * 4}, minmax(0, 1fr))">
      {#each row as k, i (i)}
        {#if k.label === null}
          <span style="grid-column: span {(k.w ?? 1) * 4}"></span>
        {:else}
          <button type="button" class="k {k.tone ?? ''}" class:on={k.act === 'shift' && keyboard.shift}
            style="grid-column: span {(k.w ?? 1) * 4}" tabindex="-1"
            onpointerdown={(e) => down(e, k)} onpointerup={up} onpointerleave={up} onpointercancel={up}
            onclick={() => click(k)}>{#if k.act === 'back'}<Icon n="back" size={20} />{:else if k.act === 'shift'}<Icon n="shift" size={20} />{:else}{k.label}{/if}</button>
        {/if}
      {/each}
    </div>
  {/each}
</div>

<style>
  .kb { display: flex; flex-direction: column; gap: 4px; padding: 6px; background: #141414; box-sizing: border-box; height: 100%;
    user-select: none; -webkit-user-select: none; touch-action: manipulation; }
  .kr { display: grid; gap: 4px; flex: 1; min-height: 0; }
  .k { min-width: 0; min-height: 0; background: #222; border: 1px solid #3a3a3a; color: #ececec; font: inherit; font-size: 16px;
    border-radius: 3px; padding: 0; display: flex; align-items: center; justify-content: center; }
  .compact .k { font-size: 15px; }
  .k:active { background: #3d3d3d; border-color: #8a8a8a; }
  .k.fn { font-size: 11px; color: #cfcfcf; background: #1b1b1b; }
  .k.ok { background: #3a3212; border-color: var(--sel); color: #f0d77a; font-weight: 600; font-size: 13px; }
  .k.on, .k.fn.on { border-color: var(--sel); color: var(--sel); background: var(--sel-bg); }
</style>
