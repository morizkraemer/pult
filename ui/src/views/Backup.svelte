<script lang="ts">
  // MA3 Menu > Backup: save the show, Oops, load another show or an older version.
  // Download / Upload move show files between pultd and this device (MA3: Save/Load to USB).
  // Pick a show and one of its versions; the keys under the lists act on the pick.
  import Icon from '../components/Icon.svelte';
  import type { IconName } from '../lib/icons';
  import { engine } from '../lib/engine.svelte';
  import NewShowPopup from '../components/NewShowPopup.svelte';
  import { psrSource } from '../lib/psrSource.svelte';
  import { scrollbar } from '../lib/scrollbar';
  import { when } from '../lib/when';

  // PROTOTYPE: ?bk=a|b|c picks the layout.
  const look = new URLSearchParams(location.search).get('bk') ?? 'a';

  type Version = { version: number; saved?: number | null };
  type ShowInfo = { slug: string; name: string; latest: number; versions: number; saved?: number | null };
  const snap = $derived(engine.snap);
  const show = $derived(engine.show);
  const loaded = $derived(snap?.show.version ?? null);
  const dirty = $derived(!!snap?.show.dirty);
  let saved = $state<ShowInfo[]>([]);
  // The loaded show is always listed, also before its first save.
  const shows = $derived(!show || saved.some((s) => s.name === show.name) ? saved : [{ slug: slugOf(show.name), name: show.name, latest: 0, versions: 0 }, ...saved]);
  let versions = $state<Version[]>([]);
  /** The picked show (null = the loaded one) and version ('now' = as it is on stage, unsaved changes included). */
  let pick = $state<string | null>(null);
  let pickV = $state<number | 'now'>('now');
  const cur = $derived(pick ?? show?.name ?? '');
  const mine = $derived(cur === show?.name);
  const picked = $derived(shows.find((s) => s.name === cur));
  let sure = $state(false);
  let newShow = $state(false);
  let msg = $state<{ text: string; error: boolean } | null>(null);
  let fileInput: HTMLInputElement;
  let psrInput: HTMLInputElement;

  const vname = (v: number) => `v${String(v).padStart(4, '0')}`;
  function slugOf(n: string) { return n.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'show'; }
  const pickName = $derived(pickV === 'now' ? `${cur} now` : `${cur} ${vname(pickV)}`);

  async function refresh() {
    try { saved = await engine.send({ cmd: 'list_shows' }); } catch { saved = []; }
    await list();
  }
  async function list() {
    const name = cur;
    let v: Version[] = [];
    try { v = (await engine.send({ cmd: 'list_versions', name })).reverse(); } catch { /* never saved */ }
    if (name === cur) versions = v;
  }
  $effect(() => { if (engine.connected) refresh(); });

  function choose(s: ShowInfo) {
    pick = s.name === show?.name ? null : s.name;
    pickV = pick ? s.latest : 'now';
    sure = false;
    versions = [];
    list();
  }
  function chooseV(v: number | 'now') { pickV = v; sure = false; }

  async function act(f: () => Promise<string>) {
    try { const text = await f(); msg = text ? { text, error: false } : null; }
    catch (e) { msg = { text: (e as Error).message, error: true }; }
    await refresh();
  }
  const save = () => act(async () => { const v = await engine.send({ cmd: 'save_show' }); return `Saved as ${vname(v.version)}`; });
  const oops = () => act(async () => { await engine.send({ cmd: 'oops' }); return 'Undid the last show change'; });
  function load() {
    if (pickV === 'now') return;
    // Loading resets playback and the programmer, so it takes a second tap.
    if (!sure) { sure = true; return; }
    const version = pickV, name = cur;
    act(async () => { await engine.send({ cmd: 'load_show', name, version }); pick = null; pickV = 'now'; sure = false; return `Loaded ${name} ${vname(version)}`; });
  }

  function saveFile(name: string, text: string) {
    const url = URL.createObjectURL(new Blob([text], { type: 'application/json' }));
    const a = document.createElement('a');
    a.href = url;
    a.download = name;
    document.body.appendChild(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }
  const download = () => act(async () => {
    if (pickV === 'now') {
      if (!show) return '';
      saveFile(`${slugOf(show.name)}.${dirty || !loaded ? 'now' : vname(loaded)}.json`, JSON.stringify(show, null, 2));
    } else {
      const r = await engine.send({ cmd: 'read_show', name: cur, version: pickV });
      saveFile(`${slugOf(cur)}.${vname(r.version)}.json`, r.file);
    }
    return `Downloaded ${pickName}`;
  });
  // Partial show read (MA3 Show Creator > Partial Show Read) from a saved version or a file on this device.
  const parts = () => act(async () => {
    if (pickV === 'now') return '';
    const r = await engine.send({ cmd: 'read_show', name: cur, version: pickV });
    await psrSource.open(r.file, `${cur} ${vname(r.version)}`);
    return '';
  });
  function fromFile(f: (text: string, name: string) => Promise<string>) {
    return (e: Event) => {
      const input = e.currentTarget as HTMLInputElement, file = input.files?.[0];
      input.value = '';
      if (file) act(async () => f(await file.text(), file.name));
    };
  }
  const upload = fromFile(async (file) => {
    const r = await engine.send({ cmd: 'import_show', file });
    pick = r.name === show?.name ? null : r.name;
    pickV = r.version;
    return `Uploaded ${r.name} as ${vname(r.version)}. Load puts it on stage.`;
  });
  const partsFile = fromFile(async (text, name) => { await psrSource.open(text, name); return ''; });
</script>

<input type="file" accept=".json,application/json" hidden bind:this={fileInput} onchange={upload} />
<input type="file" accept=".json,application/json" hidden bind:this={psrInput} onchange={partsFile} />

{#snippet key(icon: IconName, label: string, run: () => void, dead = false, cls = '')}
  <button type="button" class="k {cls}" disabled={dead} onclick={run}><Icon n={icon} /><span>{label}</span></button>
{/snippet}
{#snippet head()}
  <div class="nm">{show?.name}</div>
  <div class="state" class:err={msg?.error} class:ok={msg && !msg.error}>{#if msg}{msg.text}{:else if !loaded}Never saved{:else}{vname(loaded)}{#if dirty}<b>Unsaved changes</b>{:else}<i>All saved</i>{/if}{/if}</div>
{/snippet}
{#snippet has()}{#each [['Fixtures', show?.fixtures.length], ['Groups', show?.groups.length], ['Presets', show?.presets.length], ['Sequences', show?.sequences.length], ['Executors', show?.executors.length]] as [n, v] (n)}<span><b>{v}</b> {n}</span>{/each}{/snippet}
{#snippet kSave()}{@render key('save', 'Save', save, false, 'save')}{/snippet}
{#snippet kOops()}{@render key('undo', 'Oops', oops)}{/snippet}
{#snippet kNew()}{@render key('plus', 'New show', () => (newShow = true))}{/snippet}
{#snippet kUp()}{@render key('upload', 'Upload', () => fileInput.click())}{/snippet}
{#snippet kPsr()}{@render key('copy', 'Parts from file', () => psrInput.click())}{/snippet}
{#snippet kLoad()}{@render key('backup', sure ? 'Tap again to load' : 'Load', load, pickV === 'now', sure ? 'sure' : '')}{/snippet}
{#snippet kDown()}{@render key('download', 'Download', download)}{/snippet}
{#snippet kParts()}{@render key('copy', 'Import parts', parts, pickV === 'now')}{/snippet}

{#snippet showRows()}
  {#each shows as s (s.slug)}
    <button type="button" class="r" class:on={s.name === cur} onclick={() => choose(s)}>
      <b>{s.name}</b><span class="tag">{s.name === show?.name ? 'Loaded' : ''}</span><span class="d">{when(s.saved)}</span>
    </button>
  {/each}
{/snippet}
{#snippet versionRows()}
  {#if mine}
    <button type="button" class="r" class:on={pickV === 'now'} onclick={() => chooseV('now')}><b>Now</b><span class="tag" class:yl={dirty}>{dirty ? 'Unsaved changes' : 'All saved'}</span><span class="d"></span></button>
  {/if}
  {#each versions as v (v.version)}
    <button type="button" class="r" class:on={pickV === v.version} onclick={() => chooseV(v.version)}>
      <b>{vname(v.version)}</b><span class="tag">{mine && v.version === loaded ? 'Loaded' : ''}</span><span class="d">{when(v.saved)}</span>
    </button>
  {/each}
{/snippet}

<div class="page {look}">
  {#if look === 'a'}
    <!-- A: the loaded show on top, then shows | versions, keys under what they act on. -->
    <div class="mid">
      <div class="top"><div>{@render head()}</div>{@render kSave()}{@render kOops()}</div>
      <div class="has">{@render has()}</div>
      <div class="two">
        <section><h3>Shows</h3><div class="list" use:scrollbar>{@render showRows()}</div><div class="keys">{@render kNew()}{@render kUp()}{@render kPsr()}</div></section>
        <section><h3>Versions of {cur}</h3><div class="list" use:scrollbar>{@render versionRows()}</div><div class="keys">{@render kLoad()}{@render kDown()}{@render kParts()}</div></section>
      </div>
    </div>
  {:else if look === 'b'}
    <!-- B: one narrow column; every show is a line that opens its versions. -->
    <div class="mid">
      <div class="big">{@render head()}<div class="has">{@render has()}</div></div>
      <div class="keys">{@render kSave()}{@render kOops()}</div>
      <section>
        <div class="list" use:scrollbar>
          {#each shows as s (s.slug)}
            <button type="button" class="r sh" class:open={s.name === cur} onclick={() => choose(s)}><Icon n={s.name === cur ? 'down' : 'right'} /><b>{s.name}</b><span class="tag">{s.name === show?.name ? 'Loaded' : ''}</span><span class="d">{when(s.saved)}</span></button>
            {#if s.name === cur}<div class="sub">{@render versionRows()}</div>{/if}
          {/each}
        </div>
        <div class="keys">{@render kLoad()}{@render kDown()}{@render kParts()}</div>
      </section>
      <div class="keys">{@render kNew()}{@render kUp()}{@render kPsr()}</div>
    </div>
  {:else}
    <!-- C: shows and versions as tiles, like a pool. -->
    <div class="mid">
      <div class="top"><div>{@render head()}</div>{@render kSave()}{@render kOops()}</div>
      <h3>Shows</h3>
      <div class="tiles shows" use:scrollbar>
        {#each shows as s (s.slug)}
          <button type="button" class="t" class:on={s.name === cur} onclick={() => choose(s)}><b>{s.name}</b><span>{s.name === show?.name ? 'Loaded' : when(s.saved)}</span></button>
        {/each}
      </div>
      <div class="keys">{@render kNew()}{@render kUp()}{@render kPsr()}</div>
      <h3>Versions of {cur}</h3>
      <div class="tiles vs" use:scrollbar>
        {#if mine}<button type="button" class="t" class:on={pickV === 'now'} onclick={() => chooseV('now')}><b>Now</b><span class:yl={dirty}>{dirty ? 'Unsaved' : 'All saved'}</span></button>{/if}
        {#each versions as v (v.version)}
          <button type="button" class="t" class:on={pickV === v.version} onclick={() => chooseV(v.version)}><b>{vname(v.version)}</b><span>{when(v.saved)}</span></button>
        {/each}
      </div>
      <div class="keys">{@render kLoad()}{@render kDown()}{@render kParts()}</div>
    </div>
  {/if}
</div>

{#if newShow}
  <NewShowPopup onclose={() => (newShow = false)} ondone={(text) => { newShow = false; pick = null; pickV = 'now'; msg = { text, error: false }; refresh(); }} />
{/if}

<style>
  .page { flex: 1; min-height: 0; display: flex; justify-content: center; padding: 28px 16px; background: #0d0d0d; border: 1px solid var(--line); }
  .mid { width: 100%; max-width: 960px; min-height: 0; max-height: 800px; display: flex; flex-direction: column; gap: 16px; }
  .b .mid { max-width: 620px; max-height: none; } .c .mid { max-height: none; gap: 10px; }
  .nm { font-size: 34px; line-height: 1.1; font-weight: 700; color: #fff; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .state { margin-top: 6px; font-size: 15px; color: #a8a8a8; } .state b, .state i { margin-left: 12px; font-style: normal; font-weight: 600; } .state b, .yl { color: var(--sel) !important; }
  .state i, .ok { color: #8fd69a; } .err { color: #f0a49a; }
  .has { display: flex; flex-wrap: wrap; gap: 4px 24px; font-size: 14px; color: #8f8f8f; } .has b { color: #ddd; font-weight: 600; }
  .top { display: grid; grid-template-columns: minmax(0, 1fr) 200px 120px; gap: 8px; align-items: center; }
  h3 { margin: 0; font-size: 14px; font-weight: 600; color: #a8a8a8; } .c h3 { margin-top: 12px; }
  .two { flex: 1; min-height: 0; display: grid; grid-template-columns: 1fr 1fr; gap: 24px; }
  section { min-width: 0; min-height: 0; display: flex; flex-direction: column; gap: 8px; } .b section { flex: 1; }
  .list { flex: 1; min-height: 0; overflow-y: auto; background: #161616; }
  .r { width: 100%; height: 50px; display: flex; align-items: center; gap: 12px; padding: 0 16px; border: 0; border-bottom: 1px solid #232323; border-radius: 0; background: none; text-align: left; font: inherit; font-size: 14px; color: #a8a8a8; }
  .r b { font-size: 16px; font-weight: 600; color: #eee; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .tag { flex: 1; color: #8fd69a; white-space: nowrap; } .d { white-space: nowrap; font-variant-numeric: tabular-nums; }
  .r.on { background: #3a3215; } .r.on b { color: var(--sel); }
  .b .sh.open { background: #202020; } .sub .r { padding-left: 46px; }
  .keys { display: grid; grid-auto-flow: column; grid-auto-columns: minmax(0, 1fr); gap: 8px; }
  .k { height: 56px; min-width: 0; padding: 0 8px; display: flex; align-items: center; justify-content: center; gap: 8px; border: 0; border-radius: 0; background: #232323; color: #fff; font: inherit; font-size: 15px; font-weight: 600; line-height: 1.15; }
  .k:disabled { background: #171717; color: #5c5c5c; }
  .k.save { background: #4a3e14; color: var(--sel); } .top .k { height: 64px; } .k.save { font-size: 18px; }
  .k.sure { background: var(--sel); color: #111; }
  .tiles { display: grid; grid-template-columns: repeat(auto-fill, minmax(146px, 1fr)); gap: 6px; } .vs { min-height: 0; overflow-y: auto; }
  .t { height: 76px; min-width: 0; display: flex; flex-direction: column; align-items: flex-start; justify-content: space-between; padding: 10px 12px; border: 0; border-radius: 0; background: #262626; font: inherit; font-size: 12.5px; color: #a8a8a8; text-align: left; }
  .t b { max-width: 100%; font-size: 17px; color: #fff; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; } .t.on { background: #3a3215; box-shadow: inset 0 0 0 2px var(--sel); }
  .b .has { margin-top: 12px; }
  .c .shows { grid-template-columns: repeat(auto-fill, minmax(170px, 1fr)); }
  @media (max-width: 860px) { .two { gap: 12px; } .k { font-size: 13.5px; } .keys .k { flex-direction: column; gap: 4px; height: 60px; font-size: 13px; } .r { padding: 0 12px; } .d { font-size: 12.5px; } }
</style>
