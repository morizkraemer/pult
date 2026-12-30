<script lang="ts">
  // The user manual inside Pult (MA3 Help): Topics and Search beside the
  // page, ◀ ▶ through visited pages, zoom. Narrow, the side column folds
  // behind ☰ (as MA3's burger in a small Help window). Tapping a command in
  // the text puts it on the command line (MA3's command bot "Paste to
  // Command Line"); Please runs it.
  import { tick } from 'svelte';
  import { cellsContext, layoutPx } from '../lib/winSize';
  import { CHAPTERS, SECTIONS, TITLES, search } from '../lib/manual';
  import { help } from '../lib/help.svelte';
  import { ui } from '../lib/ui.svelte';
  import { scrollbar } from '../lib/scrollbar';
  import Icon from './Icon.svelte';

  let { autofocus = false }: { autofocus?: boolean } = $props();

  let rawW = $state(800);
  // Layout choices follow grid cells, so they match on every screen (lib/winSize layoutPx).
  const winCells = cellsContext();
  const w = $derived(layoutPx(winCells, rawW, 0).w);
  const narrow = $derived(w < 640);
  let side = $state(false);
  let page: HTMLDivElement | undefined = $state();
  let field: HTMLInputElement | undefined = $state();

  const chapter = $derived(CHAPTERS.find((c) => c.file === help.place.file) ?? CHAPTERS[0]);
  const hits = $derived(search(SECTIONS, TITLES, help.query));
  const num = (file: string) => (/^(\d+)-/.exec(file)?.[1] ?? '').replace(/^0/, '');

  // Show the heading asked for once the chapter is drawn.
  $effect(() => {
    const id = help.place.id;
    void chapter.html;
    tick().then(() => {
      if (!page) return;
      const el = id ? page.querySelector(`[id="${CSS.escape(id)}"]`) : null;
      if (el) el.scrollIntoView({ block: 'start' }); else page.scrollTop = 0;
    });
  });
  $effect(() => { if (autofocus && help.tab === 'search') tick().then(() => field?.focus()); });

  function open(file: string, id?: string) {
    help.go({ file, ...(id ? { id } : {}) });
    if (narrow) side = false;
  }
  function click(e: MouseEvent) {
    const t = e.target as HTMLElement;
    const a = t.closest<HTMLElement>('[data-link]');
    if (a) {
      e.preventDefault();
      const href = a.dataset.link!;
      if (/^https?:/.test(href)) window.open(href, '_blank', 'noopener');
      else help.go(href);
      return;
    }
    const c = t.closest<HTMLElement>('[data-cmd]');
    if (c) {
      ui.line = c.dataset.cmd!;
      ui.echo = { text: `${c.dataset.cmd}: on the command line, press Please to run it`, error: false };
    }
  }
</script>

<div class="help" bind:clientWidth={rawW} class:narrow>
  <div class="bar">
    {#if narrow}<button type="button" class="tile c ic" class:sel={side} onclick={() => (side = !side)} aria-label="Topics and search"><Icon n="menu" /></button>{/if}
    <button type="button" class="tile c ic" disabled={!help.back.length} onclick={() => help.goBack()} aria-label="Back"><Icon n="left" /></button>
    <button type="button" class="tile c ic" disabled={!help.fwd.length} onclick={() => help.goFwd()} aria-label="Forward"><Icon n="right" /></button>
    <span class="crumb">{#if chapter.file !== 'README.md'}<button type="button" class="lnk" onclick={() => open('README.md')}>Manual</button>&nbsp;›&nbsp;{/if}{chapter.title}</span>
    <span style="flex:1"></span>
    <button type="button" class="tile c ic" disabled={help.zoom <= 0.8} onclick={() => (help.zoom = Math.round((help.zoom - 0.1) * 10) / 10)} aria-label="Smaller text">A−</button>
    <button type="button" class="tile c ic" disabled={help.zoom >= 1.6} onclick={() => (help.zoom = Math.round((help.zoom + 0.1) * 10) / 10)} aria-label="Larger text">A+</button>
  </div>
  <div class="main">
    {#if !narrow || side}
      <div class="side" class:over={narrow}>
        <div class="tabs">
          <button type="button" class="tab" class:on={help.tab === 'topics'} onclick={() => (help.tab = 'topics')}>Topics</button>
          <button type="button" class="tab" class:on={help.tab === 'search'} onclick={() => { help.tab = 'search'; tick().then(() => field?.focus()); }}>Search</button>
        </div>
        {#if help.tab === 'topics'}
          <div class="list" use:scrollbar>
            {#each CHAPTERS as c (c.file)}
              {@const cur = c.file === chapter.file}
              <button type="button" class="ch" class:on={cur} onclick={() => open(c.file)}><span class="n">{num(c.file)}</span>{c.file === 'README.md' ? 'Contents' : c.title.replace(/^\d+\.\s*/, '')}</button>
              {#if cur}
                {#each c.headings.filter((h) => h.level === 2) as h (h.id)}
                  <button type="button" class="hd" class:on={help.place.id === h.id} onclick={() => open(c.file, h.id)}>{h.text}</button>
                {/each}
              {/if}
            {/each}
          </div>
        {:else}
          <div class="find"><input bind:this={field} type="search" placeholder="Search the manual" bind:value={help.query} data-calc="off" /></div>
          <div class="list" use:scrollbar>
            {#each hits as h (h.section.chapter + h.section.id)}
              <button type="button" class="hit" onclick={() => open(h.section.chapter, h.section.id)}>
                <span class="ht">{h.section.title}</span><span class="hc">{h.chapterTitle}</span><span class="hs">{h.snippet}</span>
              </button>
            {:else}
              <p class="dim">{help.query.trim() ? 'Nothing found.' : 'Type a word: Store, MIB, fade, speed master…'}</p>
            {/each}
          </div>
        {/if}
      </div>
    {/if}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="page" bind:this={page} onclick={click} style="font-size:{13 * help.zoom}px" use:scrollbar>
      <article>{@html chapter.html}</article>
    </div>
  </div>
</div>

<style>
  .help { flex: 1; min-height: 0; height: 100%; display: flex; flex-direction: column; background: #0b0b0b; font-family: system-ui, sans-serif; }
  .bar { height: 36px; flex: none; display: flex; align-items: center; gap: 2px; padding: 0 4px; border-bottom: 1px solid #262626; }
  .ic { width: 34px; height: 28px; min-height: 0; padding: 0; font-size: 12px; }
  .crumb { margin-left: 8px; color: #cfcfcf; font-size: 12px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; min-width: 0; }
  .lnk { background: none; border: 0; padding: 0; color: #8fb4e6; font: inherit; }
  .main { flex: 1; min-height: 0; display: flex; position: relative; }
  .side { width: 250px; flex: none; display: flex; flex-direction: column; border-right: 1px solid #262626; background: #101010; min-height: 0; }
  .side.over { position: absolute; z-index: 2; left: 0; top: 0; bottom: 0; width: min(300px, 90%); box-shadow: 6px 0 20px rgba(0, 0, 0, .6); }
  .tabs { display: flex; flex: none; border-bottom: 1px solid #262626; }
  .tab { flex: 1; height: 34px; background: none; border: 0; border-bottom: 2px solid transparent; color: #a8a8a8; font-size: 12px; }
  .tab.on { color: var(--sel); border-bottom-color: var(--sel); }
  .list { flex: 1; min-height: 0; overflow: auto; display: flex; flex-direction: column; padding: 4px 0; }
  .ch, .hd, .hit { flex: none; text-align: left; background: none; border: 0; color: #d0d0d0; padding: 7px 10px; font-size: 12.5px; line-height: 1.3; }
  .ch { display: flex; gap: 8px; min-height: 34px; align-items: center; }
  .ch .n { width: 16px; color: #777; text-align: right; flex: none; }
  .ch.on { color: var(--sel); }
  .hd { padding: 5px 10px 5px 34px; font-size: 12px; color: #a9a9a9; min-height: 28px; }
  .hd.on { color: #fff; background: #1d1d1d; }
  .find { padding: 6px; flex: none; }
  .find input { width: 100%; box-sizing: border-box; height: 34px; background: #000; border: 1px solid #3a3a3a; color: #eee; padding: 0 8px; font-size: 13px; }
  .hit { display: flex; flex-direction: column; gap: 2px; border-bottom: 1px solid #1c1c1c; }
  .ht { color: #eaeaea; font-weight: 600; }
  .hc { color: #8a8a8a; font-size: 11px; }
  .hs { color: #a0a0a0; font-size: 11.5px; }
  .list .dim { margin: 10px; font-size: 12px; }
  .page { flex: 1; min-width: 0; overflow: auto; padding: 0 22px 40px; }
  article { max-width: 860px; color: #d6d6d6; line-height: 1.5; }
  article :global([id]) { scroll-margin-top: 10px; }
  article :global(h1) { font-size: 1.7em; margin: .8em 0 .5em; color: #fff; }
  article :global(h2) { font-size: 1.3em; margin: 1.4em 0 .4em; color: #f0f0f0; border-bottom: 1px solid #262626; padding-bottom: .2em; }
  article :global(h3) { font-size: 1.08em; margin: 1.2em 0 .3em; color: #ececec; }
  article :global(h4) { font-size: 1em; margin: 1em 0 .3em; }
  article :global(p), article :global(ul), article :global(ol) { margin: .5em 0; }
  article :global(li) { margin: .2em 0; }
  article :global(a) { color: #8fb4e6; }
  article :global(code) { font-family: ui-monospace, Menlo, monospace; font-size: .92em; background: #1b1b1b; border: 1px solid #2a2a2a; padding: 0 4px; border-radius: 3px; color: #e8e8e8; }
  article :global(code[data-cmd]) { cursor: pointer; border-color: #4b4b2a; color: #f2e9a0; }
  article :global(code[data-cmd]:hover) { background: #2a2918; }
  article :global(pre) { background: #141414; border: 1px solid #262626; padding: 8px 10px; overflow-x: auto; line-height: 1.6; }
  article :global(pre code) { background: none; border: 0; padding: 0; }
  article :global(pre code[data-cmd]) { border: 0; }
  article :global(blockquote) { margin: .8em 0; padding: 2px 12px; border-left: 3px solid #55407a; background: #121018; color: #cfcfe0; }
  article :global(.tw) { overflow-x: auto; margin: .6em 0; }
  article :global(table) { border-collapse: collapse; font-size: .95em; }
  article :global(th), article :global(td) { border: 1px solid #2a2a2a; padding: 4px 8px; text-align: left; vertical-align: top; }
  article :global(th) { background: #171717; color: #eee; }
  .narrow .page { padding: 0 12px 40px; }
</style>
