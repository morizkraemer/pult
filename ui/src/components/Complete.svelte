<script lang="ts">
  // Completion inside a command field: the rest of the word stands faintly after
  // the typed text. Tab or a tap takes it, Up and Down step through the other
  // matches. Space writes a short form out in full. Enter stays the field's own (it runs what is typed).
  import type { Snippet } from 'svelte';
  import { complete, ghost, inline, writeOut, type Suggestion } from '../lib/complete';
  import { engine } from '../lib/engine.svelte';
  import { screens } from '../lib/screen.svelte';
  import { ui } from '../lib/ui.svelte';

  let { el, value = $bindable(), macro = false, children }: { el: HTMLInputElement | undefined; value: string; /** A macro line: also offers Wait, and Esc only hides the suggestion. */ macro?: boolean; /** The input itself. */ children: Snippet } = $props();
  let open = $state(false), at = $state(0), font = $state(''), pad = $state(0);
  const pools = $derived({ show: engine.show, macros: ui.macros, views: screens.views, sequence: ui.selectedSequence });
  const r = $derived(open ? complete(value, pools, macro) : { from: 0, list: [] });
  const typed = $derived(value.slice(r.from));
  const list = $derived(inline(typed, r.list));
  const cur = $derived(list[at]);
  const g = $derived(cur && ghost(typed, cur));

  function take(s: Suggestion) {
    value = `${value.slice(0, r.from)}${s.word} `;
    at = 0;
    queueMicrotask(() => { el?.focus(); el?.setSelectionRange(value.length, value.length); });
  }
  $effect(() => {
    const i = el;
    if (!i) return;
    const input = (e: Event) => {
      const kind = (e as InputEvent).inputType ?? '';
      if (i.selectionStart === i.value.length && !kind.startsWith('delete')) {
        const full = writeOut(i.value, pools, macro);
        // The field too, so its own binding reads the same line.
        if (full !== i.value) { i.value = full; value = full; }
      }
      // Text longer than the field scrolls, so there is no room after it.
      open = i.selectionStart === i.value.length && i.scrollWidth <= i.clientWidth; at = 0;
      const c = getComputedStyle(i);
      font = c.font; pad = parseFloat(c.paddingLeft) + parseFloat(c.borderLeftWidth);
    };
    // Later: closing the pop-up removes a focused field mid-update, where Svelte allows no state change.
    const blur = () => queueMicrotask(() => (open = false));
    // The suggestion belongs to the end of the line: gone once the caret leaves it.
    const caret = () => { if (i.selectionStart !== i.value.length) open = false; };
    const key = (e: KeyboardEvent) => {
      const n = list.length;
      if (e.key === 'Enter') open = false;
      if (e.key === 'Escape') { if (macro && n) stop(e); open = false; }
      if (e.key === 'Tab' && !e.shiftKey && cur) { stop(e); take(cur); }
      // Stepped to another match: Space means the one shown.
      if (e.key === ' ' && at > 0 && cur && !cur.name) { stop(e); take(cur); }
      if (e.key === 'ArrowDown' && n) { stop(e); at = (at + 1) % n; }
      if (e.key === 'ArrowUp' && n) { stop(e); at = (at + n - 1) % n; }
    };
    const stop = (e: Event) => { e.preventDefault(); e.stopPropagation(); };
    i.addEventListener('input', input); i.addEventListener('blur', blur); i.addEventListener('keydown', key);
    i.addEventListener('keyup', caret); i.addEventListener('pointerup', caret);
    return () => {
      i.removeEventListener('input', input); i.removeEventListener('blur', blur); i.removeEventListener('keydown', key);
      i.removeEventListener('keyup', caret); i.removeEventListener('pointerup', caret);
    };
  });
</script>

<span class="ci">
  {@render children()}
  {#if cur && g}
    <span class="gh" style:font style:padding-left="{pad}px">
      <span class="ty" aria-hidden="true">{value}</span>
      <button type="button" tabindex="-1" aria-label="Complete: {cur.word}{cur.name ? ` ${cur.name}` : ''}"
        onpointerdown={(e) => { e.preventDefault(); e.stopPropagation(); }} onclick={() => take(cur)}>
        <span class:swap={g.swap}>{g.rest}</span>{#if cur.name}<span class="nm">{cur.name}</span>{/if}
      </button>
    </span>
  {/if}
</span>

<style>
  .ci { position: relative; flex: 1; min-width: 0; display: flex; align-self: stretch; align-items: center; }
  .gh { position: absolute; inset: 0; display: flex; align-items: center; overflow: hidden; white-space: pre; pointer-events: none; }
  .ty { visibility: hidden; flex: none; }
  button { pointer-events: auto; align-self: stretch; min-width: 44px; display: flex; align-items: center; padding: 0 12px 0 0; border: 0; background: none; color: #7d7d7d; font: inherit; white-space: pre; }
  .swap { margin-left: 20px; }
  /* A name is not part of the command: in the UI font, not the line's. */
  .nm { margin-left: 10px; font-family: Inter, system-ui, sans-serif; font-size: 13px; }
</style>
