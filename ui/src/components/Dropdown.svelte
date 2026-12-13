<script lang="ts">
  // Pult's one dropdown: a list under the thing that opened it (a sheet cell, a
  // button, a Select field). Typing filters; the mouse wheel / an encoder moves
  // the list cursor. Opens above when there is no room below.
  import { listCursor } from '../lib/cursor.svelte';
  import type { Choice } from '../lib/lineCells';

  let { at, title, choices, filter = $bindable(''), none = false, numbers = true, onpick, onclose }: {
    at: DOMRect; title: string; choices: Choice[]; filter?: string; none?: boolean;
    /** false: no number column (plain options). */
    numbers?: boolean;
    onpick: (words: string | null) => void; onclose: () => void;
  } = $props();

  const W = $derived(Math.max(300, Math.min(480, at.width)));
  const left = $derived(Math.max(4, Math.min(innerWidth - W - 4, at.left)));
  const below = $derived(innerHeight - at.bottom > 260);
  let input: HTMLInputElement | undefined = $state();
  $effect(() => { input?.focus(); });
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="veil" onpointerdown={onclose}></div>
<div class="cp" style="left:{left}px;{below ? `top:${at.bottom + 2}px` : `bottom:${innerHeight - at.top + 2}px`};width:{W}px" role="dialog" aria-label={title}>
  <div class="hd"><b>{title}</b>
    <input bind:this={input} class="m" placeholder="type to filter" bind:value={filter}
      onkeydown={(e) => { if (e.key === 'Escape') onclose(); else if (e.key === 'Enter' && choices.length) onpick(choices[0].words); }} />
  </div>
  <div class="ls" class:plain={!numbers} role="listbox" aria-label={title} use:listCursor={{ items: '.opt', key: (e: HTMLElement) => e.dataset.k ?? '' }}>
    {#if none}<button type="button" role="option" aria-selected="false" class="opt" data-k="" onclick={() => onpick(null)}><span class="m n">–</span><span class="nm dim">None</span></button>{/if}
    {#each choices as c (c.words)}
      <button type="button" role="option" class="opt" class:on={c.on} aria-selected={c.on} data-k={c.words} onclick={() => onpick(c.words)}><span class="m n">{c.no}</span><span class="nm">{c.name || '—'}</span></button>
    {:else}<div class="dim none">{filter.trim() ? 'nothing matches' : 'nothing stored yet'}</div>{/each}
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 60; }
  .cp { position: fixed; z-index: 61; background: var(--win); border: 1px solid #4a4a4a; box-shadow: 0 10px 30px #000c; display: flex; flex-direction: column; }
  .hd { display: flex; align-items: center; gap: 6px; padding: 4px 6px; border-bottom: 1px solid var(--line); font-size: 12px; }
  .hd b { flex: none; color: var(--bright); font-weight: 600; }
  .hd input { flex: 1; min-width: 0; height: 28px; background: #0f0f0f; border: 1px solid #444; color: var(--bright); padding: 0 6px; font: inherit; }
  .ls { max-height: calc(8 * 32px); overflow-y: auto; }
  .opt { display: grid; grid-template-columns: 56px 1fr; align-items: center; width: 100%; height: 32px; padding: 0 8px; text-align: left;
    background: none; border: 0; border-bottom: 1px solid #1c1c1c; color: var(--text); font: inherit; cursor: pointer; }
  .opt:hover { background: #171717; }
  .plain .opt { grid-template-columns: 1fr; }
  .plain .opt .n { display: none; }
  .opt.on { background: var(--sel-bg); color: var(--sel); }
  .opt .n { color: var(--dim); font-size: 12px; }
  .opt.on .n { color: var(--sel); }
  .opt .nm { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .none { padding: 8px; }
</style>
