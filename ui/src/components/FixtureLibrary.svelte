<script lang="ts">
  import { scrollbar } from '../lib/scrollbar';
  // The one list to pick a fixture type from: the show's own types first, then
  // everything that can be added (this machine, Pult's own library in
  // fixtures/, Open Fixture Library, GDTF Share). One search filters both.
  // Tapping a library row downloads it if needed (the engine does that) and
  // copies it into the show, so the show never needs the internet again, and
  // hands it to the caller (Patch shows this list while a type is chosen).
  import { onDestroy } from 'svelte';
  import Select from './Select.svelte';
  import { engine } from '../lib/engine.svelte';
  import type { FixtureType, LibraryHit, LibrarySearchResult, LibrarySettings, LibrarySource } from '../lib/types';

  let { types, query = $bindable(''), picked, info, patched, onremove, onpick }: {
    types: FixtureType[]; query?: string; picked: string; info: (id: string) => string; patched: (id: string) => number; onremove: (id: string) => void; onpick: (id: string) => void;
  } = $props();

  const SOURCE_LABEL: Record<LibrarySource, string> = { local: 'This machine', pult: 'Pult library', ofl: 'Open Fixture Library', gdtf_share: 'GDTF Share', file: 'File' };
  const SOURCES = [{ value: 'all' as LibrarySource | 'all', label: 'All sources' }, ...(['local', 'pult', 'ofl', 'gdtf_share'] as const).map((k) => ({ value: k as LibrarySource | 'all', label: SOURCE_LABEL[k] }))];

  let source = $state<LibrarySource | 'all'>('all');
  let result = $state<LibrarySearchResult | null>(null);
  let searching = $state(false);
  let busy = $state<string | null>(null); // hit key being imported
  let error = $state('');
  // "In this show" stays folded until a search finds something in it (Moriz); a tap still flips it.
  let open = $state(false);
  $effect(() => { open = query.trim() !== ''; });
  let showLogin = $state(false);
  let settings = $state<LibrarySettings | null>(null);
  let user = $state('');
  let password = $state('');
  let fileInput: HTMLInputElement;

  const inShow = (id: string) => engine.show?.fixture_types.some((t) => t.id === id) ?? false;
  const hitKey = (h: LibraryHit) => `${h.source}:${h.key}`;

  let seq = 0;
  async function search() {
    const mine = ++seq;
    searching = true;
    try {
      const r: LibrarySearchResult = await engine.send({ cmd: 'library_search', query, sources: source === 'all' ? [] : [source] });
      if (mine === seq) result = r;
    } catch (e) {
      if (mine === seq) error = (e as Error).message;
    } finally {
      if (mine === seq) searching = false;
    }
  }

  // Search as you type (local is instant; remote lists are cached by the engine).
  let timer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    void query; void source;
    if (!engine.connected) return;
    clearTimeout(timer);
    timer = setTimeout(search, query.trim() ? 350 : 0);
    return () => clearTimeout(timer);
  });

  // Closed while a download was running: the type is in the show, but nobody asks for it any more.
  let gone = false;
  onDestroy(() => (gone = true));
  /** Waits until the show broadcast carries the new type, then picks it. */
  function announce(id: string) {
    const t0 = Date.now();
    const tick = () => {
      if (gone) return;
      if (inShow(id) || Date.now() - t0 > 3000) onpick(id);
      else setTimeout(tick, 50);
    };
    tick();
  }

  const done = (data: { fixture_type: string }) => announce(data.fixture_type);

  async function use(h: LibraryHit) {
    busy = hitKey(h);
    error = '';
    try {
      done(await engine.send({ cmd: 'library_import', source: h.source, key: h.key }));
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = null;
    }
  }

  async function importFile(ev: Event) {
    const input = ev.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    busy = 'file';
    error = '';
    try {
      const buf = new Uint8Array(await file.arrayBuffer());
      let bin = '';
      for (let i = 0; i < buf.length; i += 0x8000) bin += String.fromCharCode(...buf.subarray(i, i + 0x8000));
      done(await engine.send({ cmd: 'import_gdtf', file_base64: btoa(bin), name: file.name }));
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = null;
    }
  }

  // Whose account the engine has saved (the password never comes back).
  $effect(() => {
    if (engine.connected) engine.send({ cmd: 'library_settings' }).then((r) => (settings = r as LibrarySettings)).catch(() => {});
  });
  function openLogin() {
    showLogin = !showLogin;
    user = settings?.gdtf_share.user ?? '';
    password = '';
  }
  async function logOut() {
    try {
      settings = await engine.send({ cmd: 'library_set_settings', gdtf_share_user: '', gdtf_share_password: '' } as any);
      user = password = '';
      showLogin = false;
      search();
    } catch (e) {
      error = (e as Error).message;
    }
  }

  async function saveLogin() {
    try {
      const cmd: Record<string, unknown> = { cmd: 'library_set_settings', gdtf_share_user: user };
      if (password) cmd.gdtf_share_password = password;
      settings = await engine.send(cmd as any);
      password = '';
      showLogin = false;
      search();
    } catch (e) {
      error = (e as Error).message;
    }
  }

  // Same rule as the engine's search: spaces and punctuation don't count ("mh1" finds "MH 1").
  const norm = (x: string) => x.toLowerCase().replace(/[^\p{L}\p{N}]/gu, '');
  const mine = $derived.by(() => {
    const words = query.split(/\s+/).map(norm).filter(Boolean);
    return types.filter((t) => { const n = norm(`${t.manufacturer}${t.name}`); return words.every((w) => n.includes(w)); });
  });
  /** What can still be added: a type the show has is listed once, above. */
  const hits = $derived((result?.hits ?? []).filter((h) => !(h.source === 'local' && inShow(h.key))));
  const hitInfo = (h: LibraryHit) => [
    h.modes ? `${h.modes.length > 1 ? `${h.modes.length} modes · ` : ''}${[...new Set(h.modes.map((m) => m.footprint))].join('/')} ch` : '',
    h.source === 'gdtf_share' && h.uploader ? (h.uploader === 'Manuf.' ? 'by the manufacturer' : 'by a user') : '',
    h.hardware_verified && h.hardware_verified !== 'yes' ? (h.hardware_verified === 'partly' ? 'partly tested' : 'untested') : '',
    h.source === 'pult' && h.in_library ? 'new revision' : '',
  ].filter(Boolean).join(' · ');
  const noLogin = $derived(!(settings ? settings.gdtf_share.user && settings.gdtf_share.password_set : result?.gdtf_share_configured));
  /** The saved login was refused (wrong password …), as opposed to being offline. */
  const refused = $derived(!noLogin && !!result?.errors?.gdtf_share?.startsWith('GDTF Share:'));
  /** Sources that failed, without the raw error. A missing GDTF Share login is the footer key's job. */
  const down = $derived((Object.entries(result?.errors ?? {}) as [LibrarySource, string][]).filter(([s]) => !(s === 'gdtf_share' && (noLogin || refused))));
</script>

<div class="lib">
  <div class="search">
    <input type="search" bind:value={query} placeholder="Search fixture types" spellcheck="false" aria-label="Search fixture types" />
    <Select label="Library source" bind:value={source} options={SOURCES} />
  </div>
  {#if error}<div class="pad err">{error}</div>{/if}

  <div class="hits" use:scrollbar>
    {#if mine.length}
      <button type="button" class="sec" class:open aria-expanded={open} onclick={() => (open = !open)}>In this show <span>{mine.length}</span></button>
      {#if open}
        {#each mine as t (t.id)}
          <div class="row" class:sel={t.id === picked}>
            <button type="button" class="hit" onclick={() => onpick(t.id)}>
              <span class="nm">{t.manufacturer} <b>{t.name}</b></span><span class="d">{info(t.id)}</span>
            </button>
            {#if patched(t.id)}<span class="src">{patched(t.id)} patched</span>
            {:else}<button type="button" class="kind" onclick={() => onremove(t.id)} aria-label="Remove {t.name} from the show">Remove</button>{/if}
          </div>
        {/each}
      {/if}
    {/if}
    <div class="sec">Add from library</div>
    {#each hits as h (hitKey(h))}
      <div class="row">
        <button type="button" class="hit" disabled={busy !== null} onclick={() => use(h)}>
          <span class="nm">{h.manufacturer} <b>{h.name}</b></span>
          <span class="d">{#if busy === hitKey(h)}<span class="yl">Adding…</span>{:else}{hitInfo(h)}{/if}</span>
        </button>
        <span class="src">{SOURCE_LABEL[h.source]}</span>
      </div>
    {/each}
    {#if searching}<div class="pad dim">Searching…</div>
    {:else if result && !hits.length}<div class="pad dim">{query.trim() ? 'Nothing more found.' : 'Type a name to search online.'}</div>{/if}
    {#each down as [s, e]}<div class="pad dim" title={e}>{SOURCE_LABEL[s]} can't be reached right now.</div>{/each}
    <!-- GDTF Share's API terms ask for the credit; it ends the list instead of crowding the keys. -->
    <div class="credit">Types from Open Fixture Library (MIT) and GDTF Share · Powered by GDTF</div>
  </div>

  {#if showLogin}
    <div class="login">
      <input bind:value={user} placeholder="GDTF Share user" autocomplete="username" spellcheck="false" aria-label="GDTF Share user" />
      <input bind:value={password} type="password" autocomplete="current-password" aria-label="GDTF Share password"
        placeholder={settings?.gdtf_share.password_set ? 'password saved (type to change)' : 'password'} />
      <button type="button" class="tile c sm" onclick={saveLogin}>{noLogin ? 'Log in' : 'Save'}</button>
      {#if !noLogin}<button type="button" class="tile c sm" onclick={logOut}>Log out</button>{/if}
    </div>
    {#if refused}<div class="pad err">{result?.errors?.gdtf_share}</div>{/if}
    <div class="pad dim">Free account at gdtf-share.com. Stored only on this machine, never in a show.</div>
  {/if}
  <div class="foot">
    <button type="button" class="tile c" onclick={() => fileInput.click()} disabled={busy !== null}>{busy === 'file' ? 'Importing…' : 'Import .gdtf file'}</button>
    <button type="button" class="tile c" class:sel={showLogin} class:bad={refused} onclick={openLogin}>{noLogin ? 'Log in to GDTF Share' : refused ? 'GDTF Share: login failed' : `GDTF Share: ${settings?.gdtf_share.user ?? 'logged in'}`}</button>
    <input bind:this={fileInput} type="file" accept=".gdtf" hidden onchange={importFile} />
  </div>
</div>

<style>
  .lib { display: flex; flex-direction: column; min-height: 0; }
  .search, .login { display: flex; gap: 2px; padding: 6px 6px 4px; flex: none; }
  .search input, .login input { flex: 1; height: 40px; }
  .search :global(.sdd) { flex: none; width: 150px; height: 40px; }
  input { height: 36px; box-sizing: border-box; background: #0d0d0d; border: 1px solid var(--tile-line); color: var(--bright); border-radius: 2px; padding: 0 8px; font-size: 13px; min-width: 0; }
  input:focus { border-color: var(--sel-edge); outline: none; }
  .hits { flex: 1; min-height: 0; overflow: auto; }
  .sec { display: flex; align-items: center; gap: 7px; width: 100%; height: 34px; padding: 0 8px; border: 0; background: #1a1a1a; color: #a8a8a8; font: inherit; font-size: 11px; font-weight: 700; text-align: left; }
  .sec span { font-weight: 400; }
  button.sec { height: 44px; }
  button.sec::before { content: ''; border-left: 6px solid #8a8a8a; border-top: 4px solid transparent; border-bottom: 4px solid transparent; }
  button.sec.open::before { transform: rotate(90deg); }
  .row { display: flex; align-items: center; gap: 8px; padding-right: 8px; border-bottom: 1px solid #1f1f1f; }
  .row.sel { background: var(--sel-bg); }
  .row.sel .nm, .row.sel .nm b { color: var(--sel); }
  .hit { flex: 1; min-width: 0; min-height: 52px; display: flex; flex-direction: column; justify-content: center; gap: 2px; text-align: left; background: none; border: 0; padding: 4px 8px; }
  .row:not(.sel):hover { background: #181818; }
  .nm, .d { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .nm { font-size: 13px; color: var(--text); }
  .nm b { color: var(--bright); font-weight: 600; }
  .d { font-size: 11px; color: #8a8a8a; }
  .d:empty { display: none; }
  .src { flex: none; font-size: 11px; color: #8a8a8a; }
  .kind { flex: none; height: 36px; padding: 0 12px; border: 1px solid var(--tile-line); background: var(--tile); border-radius: 2px; font-size: 11px; color: #a8a8a8; }
  .pad { padding: 8px; font-size: 11px; }
  .sm { height: 36px; padding: 0 10px; font-size: 12px; flex: none; }
  .tile:disabled { opacity: .35; }
  .credit { padding: 10px 8px; font-size: 10px; color: #6a6a6a; }
  /* Same key row as under the patch list, so both line up. */
  .foot { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 2px; padding: 3px; border-top: 1px solid var(--line); flex: none; }
  .foot .tile { height: 46px; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .foot .tile.bad { color: var(--warn); border-color: var(--warn); }
</style>
