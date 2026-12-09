<script lang="ts">
  // MA3 Menu > Backup: save the show, Oops, load another show or an older version.
  import { engine } from '../lib/engine.svelte';
  import Window from '../components/Window.svelte';
  import NewShowPopup from '../components/NewShowPopup.svelte';

  type Version = { version: number; path: string };
  type ShowInfo = { slug: string; name: string; latest: number; versions: number };
  let shows = $state<ShowInfo[]>([]);
  let confirmShow = $state<string | null>(null);
  const snap = $derived(engine.snap);
  const show = $derived(engine.show);
  let versions = $state<Version[]>([]);
  let msg = $state<{ text: string; error: boolean } | null>(null);
  let confirmLoad = $state<number | null>(null);
  let newShow = $state(false);

  async function refresh() {
    try { versions = (await engine.send({ cmd: 'list_versions' })).reverse(); }
    catch { versions = []; }
    try { shows = await engine.send({ cmd: 'list_shows' }); }
    catch { shows = []; }
  }
  $effect(() => { if (engine.connected) refresh(); });

  async function act(f: () => Promise<string>) {
    try { msg = { text: await f(), error: false }; }
    catch (e) { msg = { text: (e as Error).message, error: true }; }
    refresh();
  }
  const save = () => act(async () => { const v = await engine.send({ cmd: 'save_show' }); return `Saved version ${v.version}`; });
  function load(v: number) {
    // Loading resets playback and the programmer, so it takes a second tap.
    if (confirmLoad !== v) { confirmLoad = v; return; }
    confirmLoad = null;
    act(async () => { await engine.send({ cmd: 'load_show', version: v }); return `Loaded version ${v}`; });
  }
  function loadShow(s: ShowInfo) {
    if (confirmShow !== s.slug) { confirmShow = s.slug; return; }
    confirmShow = null;
    act(async () => { await engine.send({ cmd: 'load_show', name: s.name }); return `Loaded ${s.name} v${s.latest}`; });
  }
  const vname = (v: number) => `v${String(v).padStart(4, '0')}`;
</script>

<div class="page">
  <div class="col">
    <Window title="Show" info={show?.name ?? ''} style="flex:none">
      <div class="kv">
        <span class="dim">Name</span><span>{show?.name}</span>
        <span class="dim">Saved version</span><span class="m">{snap?.show.version ? vname(snap.show.version) : 'never saved'}</span>
        <span class="dim">Unsaved changes</span><span class={snap?.show.dirty ? 'yl' : ''}>{snap?.show.dirty ? 'yes' : 'no'}</span>
        <span class="dim">Contents</span><span>{show?.fixtures.length} fixtures, {show?.groups.length} groups, {show?.presets.length} presets, {show?.sequences.length} sequences, {show?.executors.length} executors</span>
      </div>
      <div class="btns">
        <button type="button" class="tile c sel" onclick={save}>Save</button>
        <button type="button" class="tile c" onclick={() => act(async () => { await engine.send({ cmd: 'oops' }); return 'Undid the last show change'; })}>Oops</button>
        <button type="button" class="tile c" onclick={() => (newShow = true)}>New Show</button>
        {#if msg}<span class={msg.error ? 'err' : 'pb'}>{msg.text}</span>{/if}
      </div>
    </Window>
    <Window title="Shows" info="saved in the engine's show folder" style="flex:1">
      <table>
        <thead><tr><th>Show</th><th>Latest</th><th>Versions</th><th></th></tr></thead>
        <tbody>
          {#each shows as s (s.slug)}
            <tr class={s.name === show?.name ? 'cur' : ''}>
              <td>{s.name}</td><td class="m">{vname(s.latest)}</td><td class="m">{s.versions}</td>
              <td class="act"><button type="button" class="tile c load" class:sel={confirmShow === s.slug} onclick={() => loadShow(s)}>{confirmShow === s.slug ? 'Tap again to load' : 'Load latest'}</button></td>
            </tr>
          {:else}
            <tr><td colspan="4" class="dim">No saved shows yet.</td></tr>
          {/each}
        </tbody>
      </table>
    </Window>
  </div>
  <div class="col">
    <Window title="Versions of {show?.name ?? ''}" info="every save is a new file; nothing is overwritten" style="flex:1">
      <table>
        <thead><tr><th>Version</th><th>File</th><th></th></tr></thead>
        <tbody>
          {#each versions as v (v.version)}
            <tr class={v.version === snap?.show.version ? 'cur' : ''}>
              <td class="m">{vname(v.version)}</td><td class="m dim">{v.path}</td>
              <td class="act"><button type="button" class="tile c load" class:sel={confirmLoad === v.version} onclick={() => load(v.version)}>{confirmLoad === v.version ? 'Tap again to load' : 'Load'}</button></td>
            </tr>
          {:else}
            <tr><td colspan="3" class="dim">No saved versions yet.</td></tr>
          {/each}
        </tbody>
      </table>
    </Window>
  </div>
</div>

{#if newShow}
  <NewShowPopup onclose={() => (newShow = false)} ondone={(text) => { newShow = false; msg = { text, error: false }; refresh(); }} />
{/if}

<style>
  .page { flex: 1; min-height: 0; display: flex; gap: 2px; }
  .col { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .kv { display: grid; grid-template-columns: 160px 1fr; gap: 6px 12px; padding: 10px; font-size: 12px; }
  .btns { display: flex; gap: 2px; align-items: center; padding: 0 3px 3px; }
  .btns .tile { width: 120px; height: 46px; }
  .btns span { padding-left: 10px; }
  .act { text-align: right; }
  .load { height: 40px; width: 140px; }
  @media (max-width: 900px) { .page { flex-direction: column; overflow: auto; } }
</style>
