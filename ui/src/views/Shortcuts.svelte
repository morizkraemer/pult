<script lang="ts">
  // Menu > Keyboard shortcuts (MA3: Preferences and Timings > Keyboard Shortcuts).
  // A picture of the keyboard with what each key does. Tap a key, or press it,
  // and pick what it does below; it counts at once. The list is kept in the show.
  import '../center.css';
  import SetCell from '../components/SetCell.svelte';
  import Icon from '../components/Icon.svelte';
  import { scrollbar } from '../lib/scrollbar';
  import { COMMAND_KEYS, CONTROLLER_KEYS } from '../lib/commandKeys';
  import { POPUP_PAGES, POPUP_PAD, LONG, type Section } from '../lib/keysPopup.svelte';
  import { shortcuts, keyText, doesText, put, DEFAULTS, type ShortcutDoes } from '../lib/shortcuts.svelte';
  import { rows, LAST, nameOf, guess, fits, type Cap, type Layout } from '../lib/keyboardMap';

  // The pages of the Keys pop-up, so a key is found where it sits there.
  const PAGES: { id: string; name: string; sections: Section[] }[] = [
    { id: 'keys', name: 'Keys', sections: POPUP_PAGES.keys },
    { id: 'options', name: 'Options', sections: POPUP_PAGES.options },
    { id: 'pad', name: 'Number pad', sections: [{ name: 'Number pad', keys: POPUP_PAD }] },
    { id: 'more', name: 'More', sections: [{ name: 'Encoders, steps and cursor', keys: CONTROLLER_KEYS.map((k) => k.l).filter((l) => l !== 'Shortcuts') }] },
  ];
  // Anything a command key has that the pop-up leaves out still gets a place.
  const placed = new Set(PAGES.flatMap((p) => p.sections.flatMap((x) => x.keys)));
  const rest = COMMAND_KEYS.map((k) => k.l).filter((l) => !placed.has(l));
  if (rest.length) PAGES[3].sections.push({ name: 'Other', keys: rest });
  const EXAMPLES = [
    { cmd: 'Go+ Executor 1.101', run: true }, { cmd: 'Off Executor 1.101', run: true },
    { cmd: 'Group 1 At', run: false }, { cmd: 'Store Cue', run: false },
  ];
  const LAYOUT = 'pult.keyboardLayout';

  let layout = $state<Layout>((localStorage.getItem(LAYOUT) as Layout | null) ?? guess(navigator.language));
  let shift = $state(false);
  let key = $state<string | null>(null);
  let page = $state('keys');
  let cmd = $state('');
  let run = $state(true);
  let error = $state('');
  let sure = $state(false);

  const does = $derived(new Map(shortcuts.list.map((s) => [s.key, s.does])));
  const now = $derived(key ? does.get(key) : undefined);
  let width = $state(1000);
  const long = (d: ShortcutDoes) => ('key' in d ? (LONG[d.key] ?? d.key) : doesText(d));
  /** On the key itself: the pop-up's short names (Sequ, Exec) when keys are narrow. */
  const brief = (d: ShortcutDoes) => (width < 900 && 'key' in d ? d.key : long(d));
  /** A key's shortcut name on the layer shown; Shift only makes another key of letters and named keys. */
  function nameAt(c: Cap): string | null {
    const n = nameOf(c.code, layout);
    if (c.fixed) return null;
    return !shift ? n : n.length > 1 || /^[a-z]$/.test(n) ? `shift+${n}` : null;
  }
  const drawn = $derived(new Set([...rows(layout).flat(), ...LAST].filter((c) => !c.fixed).map((c) => nameOf(c.code, layout))));
  /** Bound or picked keys this keyboard's picture doesn't have ("*", "!"). */
  const extra = $derived([...new Set([...does.keys(), ...(key ? [key] : [])])].filter((n) => !drawn.has(n.replace(/^shift\+/, ''))).slice(0, 5));

  function pick(name: string) {
    key = name; error = '';
    shift = name.startsWith('shift+');
    const d = does.get(name);
    if (d && 'cmd' in d) { page = 'own'; cmd = d.cmd; run = d.run; return; }
    cmd = ''; run = true;
    if (d) page = PAGES.find((p) => p.sections.some((s) => s.keys.includes(d.key)))?.id ?? page;
  }
  $effect(() => {
    shortcuts.picking = (name, code) => {
      const l = fits(layout, code, name.replace(/^shift\+/, ''));
      if (l !== layout) { layout = l; localStorage.setItem(LAYOUT, l); }
      pick(name);
    };
    return () => (shortcuts.picking = null);
  });
  async function save(list: Parameters<typeof shortcuts.save>[0]) {
    try { await shortcuts.save(list); error = ''; } catch (e) { error = (e as Error).message; }
  }
  const set = (d: ShortcutDoes) => key && save(put(shortcuts.list, { key, does: d }));
  const own = () => cmd.trim() && set({ cmd: cmd.trim(), run });
  function clear() { cmd = ''; void save(shortcuts.list.filter((s) => s.key !== key)); }
  function defaults() {
    if (!sure) { sure = true; setTimeout(() => (sure = false), 3000); return; }
    sure = false; key = null; void save(null);
  }
</script>

{#snippet cap(c: Cap)}
  {#if c.code.startsWith('Shift')}
    <button type="button" class="key mod" class:cur={shift} style:flex-grow={c.w} aria-pressed={shift} onclick={() => { shift = !shift; key = null; }}><span class="c">Shift</span></button>
  {:else}
    {@const n = nameAt(c)}{@const d = n ? does.get(n) : undefined}
    <button type="button" class="key" class:bound={!!d} class:cur={!!n && key === n} style:flex-grow={c.w} disabled={!n} aria-label={n ? `${keyText(n)}: ${d ? long(d) : 'nothing'}` : c.fixed} onclick={() => n && pick(n)}>
      <span class="c">{#if c.code.startsWith('Arrow')}<Icon n={c.code.slice(5).toLowerCase() as 'left'} size={14} />{:else}{c.fixed ?? keyText(nameOf(c.code, layout))}{/if}</span>
      <span class="d">{c.code === 'F10' ? 'ShCuts' : d ? brief(d) : ''}</span>
    </button>
  {/if}
{/snippet}

<div class="midpage sc">
  <div class="mid">
    <div class="top">
      <p class:err={!!error}>{error || 'Tap a key or press it, then pick what it does.'}</p>
      <div><SetCell name="Shortcuts (F10)" on={shortcuts.on} toggle={() => shortcuts.toggle()} hint="Same as ShCuts in the header" /></div>
      <div><SetCell name="Load defaults" value={sure ? 'Tap again' : DEFAULTS.map((s) => keyText(s.key)).join(' ')} run={defaults} hint="Only S Store, C Clear, D Delete and L Label" /></div>
    </div>
    <div class="kb" bind:clientWidth={width} role="group" aria-label="Keyboard">
      {#each rows(layout) as r, i (i)}<div class="r">{#each r as c (c.code)}{@render cap(c)}{/each}{#if i === 0}<span style:flex-grow="1.5"></span>{/if}</div>{/each}
      <div class="r">
        <span class="xs" style:flex-grow="5">{#each extra as n (n)}{@const d = does.get(n)}<button type="button" class="key" class:bound={!!d} class:cur={key === n} onclick={() => pick(n)}><span class="c">{keyText(n)}</span><span class="d">{d ? brief(d) : ''}</span></button>{/each}</span>
        {#each LAST as c (c.code)}{@render cap(c)}{/each}
      </div>
    </div>
    <section class="what" class:none={!key}>
      <header>
        <span class="kn">{key ? keyText(key) : 'No key'}</span>
        <div class="tabs" role="tablist">
          {#each [...PAGES, { id: 'own', name: 'Own command' }] as p (p.id)}<button type="button" role="tab" aria-selected={page === p.id} disabled={!key} onclick={() => (page = p.id)}>{p.name}</button>{/each}
        </div>
        <button type="button" class="no" disabled={!now} onclick={clear}>Does nothing</button>
      </header>
      <div class="body" use:scrollbar>
        {#if page === 'own'}
          <div class="own">
            <label class="f"><span class="n">Command</span><input bind:value={cmd} disabled={!key} placeholder="Go+ Executor 1.101" autocomplete="off" spellcheck="false" onchange={own} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} /></label>
            <div><SetCell name="Run at once" on={run} dead={!key} toggle={() => { run = !run; own(); }} hint="On: like typing it and pressing Please. Off: it goes on the command line and you finish it." /></div>
          </div>
          <h5>Examples</h5>
          <div class="g ex">{#each EXAMPLES as x (x.cmd)}<button type="button" disabled={!key} onclick={() => { cmd = x.cmd; run = x.run; own(); }}>{x.cmd}{x.run ? '' : ' …'}</button>{/each}</div>
        {:else}
          {#each PAGES.find((p) => p.id === page)!.sections as s (s.name)}
            {#if page !== 'pad'}<h5>{s.name}</h5>{/if}
            <div class="g">{#each s.keys as k (k)}<button type="button" class:cur={!!now && 'key' in now && now.key === k} disabled={!key} onclick={() => set({ key: k })}>{LONG[k] ?? k}</button>{/each}</div>
          {/each}
        {/if}
      </div>
    </section>
  </div>
</div>

<style>
  .sc { padding: 16px; } .sc .mid { max-width: 1280px; gap: 14px; }
  .top { flex: none; display: flex; gap: 8px; height: 56px; }
  .top p { flex: 1; margin: 0; align-self: center; font-size: 15px; color: #b8b8b8; } .top > div { width: 180px; }
  .kb { flex: none; display: flex; flex-direction: column; gap: 4px; }
  .r { display: flex; gap: 4px; height: 52px; }
  .r > * { flex: 1 1 0; min-width: 0; }
  .xs { display: flex; gap: 4px; } .xs .key { flex: 0 1 25%; }
  .key { min-width: 0; padding: 6px 7px; display: flex; flex-direction: column; justify-content: space-between; align-items: flex-start; border: 0; border-radius: 4px; background: #1c1c1c; color: #8f8f8f; font: inherit; text-align: left; }
  .c { font-size: 12px; line-height: 1.1; white-space: nowrap; } .d { max-width: 100%; max-height: 28px; font-size: 13px; line-height: 14px; font-weight: 700; overflow: hidden; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; }
  .key.bound { background: #333; color: #c4c4c4; } .key.bound .d { color: #fff; }
  .key.cur { background: var(--sel-bg); color: var(--sel); box-shadow: inset 0 0 0 1px var(--sel); } .key.cur .d { color: var(--sel); }
  .key:disabled { background: #131313; color: #5c5c5c; }
  .what { flex: 1; min-height: 0; display: flex; flex-direction: column; background: #161616; }
  .what header { gap: 0; height: 48px; align-items: stretch; background: #202020; }
  .kn { flex: none; min-width: 96px; padding: 0 16px; align-self: center; font-size: 18px; font-weight: 700; color: var(--sel); } .none .kn { color: #6f6f6f; }
  .tabs { flex: 1; min-width: 0; display: flex; }
  .what header button { min-width: 48px; padding: 0 16px; border: 0; border-radius: 0; background: none; color: #b8b8b8; font: inherit; font-size: 14px; font-weight: 600; white-space: nowrap; }
  .what header [aria-selected='true'] { color: var(--sel); box-shadow: inset 0 -2px var(--sel); }
  .what header .no { background: #2a2a2a; color: #fff; }
  .what header button:disabled { color: #5c5c5c; box-shadow: none; }
  .body { flex: 1; min-height: 0; overflow-y: auto; padding: 4px 12px 12px; }
  h5 { margin: 10px 0 6px; font-size: 13px; font-weight: 600; color: #a8a8a8; }
  .g { display: grid; grid-template-columns: repeat(10, minmax(0, 1fr)); gap: 4px; } .body > .g:first-child { margin-top: 10px; }
  .g button { height: 48px; min-width: 0; padding: 0 4px; border: 0; border-radius: 0; background: #262626; color: #fff; font: inherit; font-size: 13px; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .g .cur { background: var(--sel-bg); color: var(--sel); box-shadow: inset 0 0 0 1px var(--sel); }
  .g button:disabled { background: #1a1a1a; color: #5c5c5c; }
  .g.ex { grid-template-columns: repeat(4, minmax(0, 1fr)); }
  .own { display: flex; gap: 8px; height: 60px; margin-top: 10px; } .own .f { flex: 1; } .own > div { width: 180px; }
  @media (max-width: 900px) {
    .sc { padding: 12px 8px; } .key { padding: 6px 4px; } .d { font-size: 11px; letter-spacing: -.2px; } .r { gap: 3px; }
    .g { grid-template-columns: repeat(5, minmax(0, 1fr)); } .g.ex { grid-template-columns: 1fr 1fr; }
    .kn { min-width: 72px; padding: 0 10px; } .what header button { padding: 0 10px; font-size: 13px; } .top > div { width: 150px; }
  }
</style>
