<script lang="ts">
  // The completion list of a command field: opens while typing, Tab takes the
  // marked entry, the arrows move the mark, a tap takes one. Enter stays the
  // field's own (it runs what is typed).
  import { complete, type Suggestion } from '../lib/complete';
  import { engine } from '../lib/engine.svelte';
  import { screens } from '../lib/screen.svelte';
  import { ui } from '../lib/ui.svelte';

  let { el, value = $bindable(), macro = false }: { el: HTMLInputElement | undefined; value: string; /** A macro line: also offers Wait, and Esc only closes the list. */ macro?: boolean } = $props();
  const MAX = 8;
  let open = $state(false), at = $state(0), box = $state<DOMRect | null>(null);
  const r = $derived(open ? complete(value, { show: engine.show, macros: ui.macros, views: screens.views, sequence: ui.selectedSequence }, macro) : { from: 0, list: [] });
  const first = $derived(Math.max(0, Math.min(at - MAX + 1, r.list.length - MAX)));
  const above = $derived(!!box && innerHeight - box.bottom < MAX * 40 + 40);

  function take(s: Suggestion) {
    value = `${value.slice(0, r.from)}${s.word} `;
    at = 0;
    queueMicrotask(() => { el?.focus(); el?.setSelectionRange(value.length, value.length); });
  }
  $effect(() => {
    const i = el;
    if (!i) return;
    const input = () => { open = i.selectionStart === i.value.length; at = 0; box = i.getBoundingClientRect(); };
    const blur = () => (open = false);
    const key = (e: KeyboardEvent) => {
      const n = r.list.length;
      if (e.key === 'Enter') open = false;
      if (e.key === 'Escape') { if (macro && n) stop(e); open = false; }
      if (e.key === 'Tab' && !e.shiftKey && n) { stop(e); take(r.list[at]); }
      if (e.key === 'ArrowDown' && n) { stop(e); at = (at + 1) % n; }
      if (e.key === 'ArrowUp' && n) { stop(e); at = (at + n - 1) % n; }
    };
    const stop = (e: Event) => { e.preventDefault(); e.stopPropagation(); };
    i.addEventListener('input', input); i.addEventListener('blur', blur); i.addEventListener('keydown', key);
    return () => { i.removeEventListener('input', input); i.removeEventListener('blur', blur); i.removeEventListener('keydown', key); };
  });
  // On <body>, as a transformed pop-up would move and clip a fixed list.
  function portal(node: HTMLElement) { document.body.appendChild(node); return { destroy() { node.remove(); } }; }
</script>

{#if r.list.length && box}
  <div use:portal class="co" role="listbox" aria-label="Completion" style="left:{box.left}px;{above ? `bottom:${innerHeight - box.top + 6}px` : `top:${box.bottom + 4}px`}">
    {#each r.list.slice(first, first + MAX) as s, i (s.word)}
      <button type="button" role="option" aria-selected={first + i === at} class:on={first + i === at} onpointerdown={(e) => { e.preventDefault(); e.stopPropagation(); }} onclick={() => take(s)}>
        <b>{s.word}</b>{#if s.name}<span>{s.name}</span>{/if}{#if first + i === at}<kbd>Tab</kbd>{/if}</button>
    {/each}
    {#if r.list.length > MAX}<div class="more">{r.list.length - MAX} more, keep typing</div>{/if}
  </div>
{/if}

<style>
  .co { position: fixed; z-index: 60; width: 300px; background: #1a1a1a; border: 1px solid #555; box-shadow: 0 10px 30px #000; }
  button { width: 100%; height: 40px; display: flex; align-items: center; gap: 12px; padding: 0 12px; border: 0; border-bottom: 1px solid #101010; border-radius: 0; background: none; color: var(--bright); font: inherit; font-size: 14px; text-align: left; }
  b { min-width: 34px; font-weight: 600; } span { flex: 1; min-width: 0; color: #a8a8a8; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .on { background: var(--sel-bg); color: var(--sel); } .on span { color: var(--sel); }
  kbd { margin-left: auto; padding: 2px 7px; border: 1px solid var(--sel-line); border-radius: 3px; font: 11px var(--mono); }
  .more { padding: 7px 12px; font-size: 11px; color: #8a8a8a; }
</style>
