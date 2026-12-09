<script lang="ts">
  import { scrollbar } from '../lib/scrollbar';
  // MA3-style "Import fixture type": search the local library, Pult's own
  // library (built in, fixtures/ in the repo), Open Fixture Library and GDTF Share, and copy a type into the show. Downloads happen
  // in the engine only when a type is picked; the show then holds its own
  // copy, so it never needs the internet again. A .gdtf file can be
  // imported by hand too.
  import { engine } from '../lib/engine.svelte';
  import type { LibraryHit, LibrarySearchResult, LibrarySettings, LibrarySource } from '../lib/types';

  let { onAdded }: { onAdded?: (typeId: string) => void } = $props();

  const SOURCES: { key: LibrarySource | 'all'; label: string }[] = [
    { key: 'all', label: 'All' },
    { key: 'local', label: 'This machine' },
    { key: 'pult', label: 'Pult library' },
    { key: 'ofl', label: 'Open Fixture Library' },
    { key: 'gdtf_share', label: 'GDTF Share' },
  ];
  const SOURCE_LABEL: Record<LibrarySource, string> = { local: 'Library', pult: 'Pult', ofl: 'OFL', gdtf_share: 'GDTF Share', file: 'File' };

  let query = $state('');
  let source = $state<LibrarySource | 'all'>('all');
  let result = $state<LibrarySearchResult | null>(null);
  let searching = $state(false);
  let busy = $state<string | null>(null); // hit key being imported
  let msg = $state<{ text: string; error: boolean } | null>(null);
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
      if (mine === seq) msg = { text: (e as Error).message, error: true };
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

  /** Waits until the show broadcast carries the new type, then tells the parent. */
  function announce(id: string) {
    const t0 = Date.now();
    const tick = () => {
      if (inShow(id) || Date.now() - t0 > 3000) onAdded?.(id);
      else setTimeout(tick, 50);
    };
    tick();
  }

  function done(data: any) {
    const modes = (data.modes as { name: string; footprint: number }[]).map((m) => `${m.name} (${m.footprint})`).join(', ');
    msg = { text: `${data.replaced ? 'Replaced' : 'Added'} ${data.manufacturer} ${data.name}: ${modes}`, error: false };
    announce(data.fixture_type);
    if (result) search(); // refresh "in library" marks
  }

  async function use(h: LibraryHit) {
    busy = hitKey(h);
    msg = null;
    try {
      done(await engine.send({ cmd: 'library_import', source: h.source, key: h.key }));
    } catch (e) {
      msg = { text: (e as Error).message, error: true };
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
    msg = null;
    try {
      const buf = new Uint8Array(await file.arrayBuffer());
      let bin = '';
      for (let i = 0; i < buf.length; i += 0x8000) bin += String.fromCharCode(...buf.subarray(i, i + 0x8000));
      done(await engine.send({ cmd: 'import_gdtf', file_base64: btoa(bin), name: file.name }));
    } catch (e) {
      msg = { text: (e as Error).message, error: true };
    } finally {
      busy = null;
    }
  }

  async function openLogin() {
    showLogin = !showLogin;
    if (!showLogin) return;
    try {
      settings = await engine.send({ cmd: 'library_settings' });
      user = settings!.gdtf_share.user;
      password = '';
    } catch (e) {
      msg = { text: (e as Error).message, error: true };
    }
  }

  async function saveLogin() {
    try {
      const cmd: Record<string, unknown> = { cmd: 'library_set_settings', gdtf_share_user: user };
      if (password) cmd.gdtf_share_password = password;
      settings = await engine.send(cmd as any);
      password = '';
      showLogin = false;
      msg = { text: 'GDTF Share login saved on this machine.', error: false };
      search();
    } catch (e) {
      msg = { text: (e as Error).message, error: true };
    }
  }

  const modesText = (h: LibraryHit) => h.modes?.map((m) => `${m.name} (${m.footprint})`).join(', ') ?? '';
  const errors = $derived(Object.entries(result?.errors ?? {}) as [LibrarySource, string][]);
</script>

<div class="lib">
  <div class="search">
    <input type="search" bind:value={query} placeholder="Manufacturer or fixture, e.g. robe spiider" spellcheck="false" aria-label="Search fixture types" />
    <button type="button" class="tile c sm" onclick={() => fileInput.click()} disabled={busy !== null}>{busy === 'file' ? 'Importing…' : 'Import .gdtf…'}</button>
    <input bind:this={fileInput} type="file" accept=".gdtf" hidden onchange={importFile} />
  </div>
  <div class="chips">
    {#each SOURCES as s}<button type="button" class="kind" class:on={source === s.key} onclick={() => (source = s.key)}>{s.label}</button>{/each}
    <span style="flex:1"></span>
    <button type="button" class="kind" class:on={showLogin} onclick={openLogin}>GDTF Share login</button>
  </div>

  {#if showLogin}
    <div class="login">
      <input bind:value={user} placeholder="GDTF Share user" autocomplete="username" spellcheck="false" aria-label="GDTF Share user" />
      <input bind:value={password} type="password" autocomplete="current-password" aria-label="GDTF Share password"
        placeholder={settings?.gdtf_share.password_set ? 'password saved (type to change)' : 'password'} />
      <button type="button" class="tile c sm" onclick={saveLogin}>Save</button>
    </div>
    <div class="pad dim">Free account at gdtf-share.com. Stored only on this machine, in the engine's library folder, never in a show.</div>
  {/if}

  {#if msg}<div class="pad {msg.error ? 'err' : 'pb'}">{msg.text}</div>{/if}
  {#each errors as [s, e]}<div class="pad dim">{e.startsWith(SOURCE_LABEL[s]) ? e : `${SOURCE_LABEL[s]}: ${e}`}</div>{/each}

  <div class="hits" use:scrollbar>
    {#if searching && !result}<div class="pad dim">Searching…</div>{/if}
    {#if result && !result.hits.length}
      <div class="pad dim">{query.trim() ? 'Nothing found.' : 'The library on this machine is empty. Type to search online.'}</div>
    {/if}
    {#each result?.hits ?? [] as h (hitKey(h))}
      <button type="button" class="hit" disabled={busy !== null} onclick={() => use(h)}>
        <div class="t">
          <span class="nm">{h.manufacturer} <b>{h.name}</b></span>
          <span class="tag src-{h.source}">{SOURCE_LABEL[h.source]}</span>
          {#if h.uploader}<span class="tag" class:mf={h.uploader === 'Manuf.'}>{h.uploader === 'Manuf.' ? 'Manufacturer' : 'User'}</span>{/if}
        </div>
        <div class="d dim">
          {#if busy === hitKey(h)}<span class="yl">Downloading…</span>
          {:else if h.source === 'local' && inShow(h.key)}In this show · tap to refresh
          {:else if h.source === 'local'}On this machine · tap to add to the show
          {:else if h.source === 'pult'}{h.in_library ? 'New revision · tap to update' : 'Built in · tap to add'}
          {:else if h.in_library}Downloaded before · tap to add
          {:else}Tap to download and add{/if}
          {#if h.revision}<span> · rev {h.revision}</span>{/if}
          {#if h.hardware_verified && h.hardware_verified !== 'yes'}<span> · {h.hardware_verified === 'partly' ? 'partly tested on a real fixture' : 'not yet tested on a real fixture'}</span>{/if}
          {#if h.modes}<span> · {h.modes.length === 1 ? 'mode' : 'modes'} {modesText(h)}</span>{/if}
        </div>
      </button>
    {/each}
    {#if searching && result}<div class="pad dim">Searching…</div>{/if}
  </div>
  <div class="foot dim">Open Fixture Library (MIT) · Powered by GDTF</div>
</div>

<style>
  .lib { display: flex; flex-direction: column; min-height: 0; }
  .search, .login { display: flex; gap: 2px; padding: 8px 8px 4px; }
  .search input, .login input { flex: 1; }
  .chips { display: flex; gap: 2px; padding: 0 8px 4px; flex-wrap: wrap; }
  .kind { height: var(--chip-h); padding: 0 8px; border: 1px solid var(--tile-line); background: var(--tile); border-radius: 2px; font-size: 10px; color: #a8a8a8; }
  .kind.on { border-color: var(--sel-line); color: var(--sel); background: var(--sel-bg); }
  input { height: 34px; background: #0d0d0d; border: 1px solid var(--tile-line); color: var(--bright); border-radius: 2px; padding: 0 6px; font-size: 13px; min-width: 0; }
  input:focus { border-color: var(--sel-edge); outline: none; }
  .sm { height: 34px; padding: 0 10px; font-size: 11px; }
  .tile:disabled { opacity: .35; }
  .pad { padding: 2px 8px 4px; font-size: 11px; }
  .hits { max-height: 280px; overflow: auto; border-top: 1px solid var(--line); }
  .hit { display: block; width: 100%; text-align: left; background: none; border: 0; border-bottom: 1px solid #1f1f1f; padding: 6px 8px; }
  .hit:hover:not(:disabled) { background: #181818; }
  .hit:active:not(:disabled) { background: var(--sel-bg); }
  .hit:disabled { cursor: default; }
  .t { display: flex; gap: 6px; align-items: center; min-width: 0; }
  .nm { flex: 1; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; color: var(--text); }
  .nm b { color: var(--bright); font-weight: 600; }
  .d { font-size: 10px; margin-top: 2px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .tag { flex: none; font-size: 9px; padding: 1px 4px; border: 1px solid var(--tile-line); border-radius: 2px; color: #a8a8a8; }
  .tag.src-local { border-color: var(--run-line); color: var(--run); }
  .tag.src-pult { border-color: var(--sel-line); color: var(--sel); }
  .tag.mf { color: var(--bright); }
  .foot { font-size: 9px; padding: 4px 8px 6px; text-align: right; }
</style>
