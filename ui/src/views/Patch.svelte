<script lang="ts">
  // Patch editing, staged like MA3's patch: changes collect in a draft, the
  // table and universe map show the draft, and Apply sends one edit_batch
  // (all or nothing, Oops undoes it). Discard drops the draft.
  import { engine } from '../lib/engine.svelte';
  import Window from '../components/Window.svelte';
  import FixtureLibrary from '../components/FixtureLibrary.svelte';
  import type { Fixture } from '../lib/types';
  import { changeCount, conflicts, fmtAddress, firstFree, footprint, freeIds, parseAddress, patchEdits, toDraft, type DraftFixture } from '../lib/patch';

  const show = $derived(engine.show);
  const types = $derived(show?.fixture_types ?? []);
  const live = $derived(show?.fixtures ?? []);

  let draft = $state<DraftFixture[]>([]);
  let edited = $state(false);
  let msg = $state<{ text: string; error: boolean } | null>(null);
  $effect(() => { if (!edited) draft = toDraft($state.snapshot(live) as Fixture[]); });

  let sel = $state<number[]>([]);
  let universe = $state(1);
  const touch = () => { edited = true; msg = null; };

  const sorted = $derived([...draft].sort((a, b) => a.id - b.id));
  const problems = $derived(conflicts(types, draft));
  const counts = $derived(changeCount(live, draft));
  const dirty = $derived(edited && counts.added + counts.changed + counts.deleted > 0);
  const typeName = (id: string) => { const t = types.find((x) => x.id === id); return t ? `${t.manufacturer} ${t.name}`.trim() : id; };
  const modesOf = (id: string) => types.find((t) => t.id === id)?.modes ?? [];
  const groupsOf = (id: number) => (show?.groups ?? []).filter((g) => g.fixtures.includes(id)).map((g) => g.name).join(', ');
  const rowState = (f: DraftFixture) => {
    const o = live.find((x) => x.id === f.from);
    if (!o) return 'new';
    const { from: _, ...now } = $state.snapshot(f);
    if (o.id !== f.id) return `was ${o.id}`;
    return JSON.stringify(o) !== JSON.stringify(now) ? 'changed' : '';
  };
  const deleted = $derived(live.filter((f) => !draft.some((d) => d.from === f.id)));

  function click(id: number, e: MouseEvent) {
    if (e.shiftKey && sel.length) {
      const ids = sorted.map((f) => f.id);
      const a = ids.indexOf(sel[sel.length - 1]), b = ids.indexOf(id);
      const range = ids.slice(Math.min(a, b), Math.max(a, b) + 1);
      sel = [...new Set([...sel, ...range])];
    } else sel = sel.includes(id) ? sel.filter((x) => x !== id) : [...sel, id];
  }
  const selected = $derived(sorted.filter((f) => sel.includes(f.id)));
  const one = $derived(selected.length === 1 ? selected[0] : null);

  // ── edits on the selection ──
  function setType(fs: DraftFixture[], type: string) {
    touch();
    const mode = modesOf(type)[0]?.name ?? '';
    for (const f of fs) { f.fixture_type = type; f.mode = mode; }
  }
  function setMode(fs: DraftFixture[], mode: string) { touch(); for (const f of fs) f.mode = mode; }
  function unpatch() { touch(); for (const f of selected) f.patch = null; }
  function remove() { touch(); draft = draft.filter((f) => !sel.includes(f.id)); sel = []; }

  let addrText = $state('');
  let addrErr = $state('');
  $effect(() => { addrText = one ? (one.patch ? fmtAddress(one.patch) : '') : ''; addrErr = ''; });
  /** One fixture: that address. Several: back to back from there, in ID order. */
  function repatch() {
    const p = parseAddress(addrText, universe);
    if (p === undefined) { addrErr = 'Type universe.address, like 2.101, or just an address'; return; }
    addrErr = ''; touch();
    if (!p) { for (const f of selected) f.patch = null; return; }
    let a = p.address;
    for (const f of selected) { f.patch = { universe: p.universe, address: a }; a += Math.max(1, footprint(types, f)); }
    universe = p.universe;
  }
  function nextFree() {
    const size = selected.reduce((n, f) => n + Math.max(1, footprint(types, f)), 0);
    const a = firstFree(types, draft, universe, size, 1, 1, sel);
    if (a === null) { addrErr = `No room for ${size} channels in universe ${universe}`; return; }
    addrText = `${universe}.${a}`; repatch();
  }

  let idText = $state('');
  $effect(() => { idText = one ? String(one.id) : ''; });
  function setId() {
    if (!one) return;
    const id = parseInt(idText);
    if (!(id >= 1) || id === one.id) { idText = String(one.id); return; }
    if (draft.some((f) => f.id === id)) { addrErr = `Fixture ${id} already exists`; idText = String(one.id); return; }
    touch(); one.id = id; sel = [id];
  }

  // ── add fixtures ──
  let addType = $state('');
  let showLib = $state(false);
  let addMode = $state('');
  let addCount = $state(1);
  let addId = $state(1);
  let addName = $state('');
  let addAddr = $state('');
  let addErr = $state('');
  $effect(() => { if (!addType && types.length) addType = types[0].id; });
  $effect(() => { const ms = modesOf(addType); if (!ms.some((m) => m.name === addMode)) addMode = ms[0]?.name ?? ''; });
  const addSize = $derived(footprint(types, { fixture_type: addType, mode: addMode }));
  // Suggestions follow the draft until the user types their own.
  let idTouched = false, nameTouched = false, addrTouched = false;
  $effect(() => { if (!idTouched) addId = freeIds(draft, Math.max(0, ...draft.map((f) => f.id)) + 1, Math.max(1, addCount)); });
  $effect(() => { if (!nameTouched) addName = types.find((t) => t.id === addType)?.name ?? ''; });
  $effect(() => {
    if (addrTouched) return;
    const a = firstFree(types, draft, universe, addSize, Math.max(1, addCount));
    addAddr = a === null ? '' : `${universe}.${a}`;
  });
  function add() {
    const n = Math.max(1, Math.min(512, Math.floor(addCount)));
    const p = parseAddress(addAddr, universe);
    if (p === undefined) { addErr = 'Address: universe.address, like 1.1, or empty for unpatched'; return; }
    for (let i = 0; i < n; i++) if (draft.some((f) => f.id === addId + i)) { addErr = `Fixture ${addId + i} already exists`; return; }
    addErr = ''; touch();
    const made: DraftFixture[] = [];
    for (let i = 0; i < n; i++) {
      made.push({
        id: addId + i, name: n > 1 ? `${addName} ${i + 1}` : addName, fixture_type: addType, mode: addMode,
        patch: p ? { universe: p.universe, address: p.address + i * Math.max(1, addSize) } : null,
      });
    }
    draft = [...draft, ...made];
    sel = made.map((f) => f.id);
    if (p) universe = p.universe;
    idTouched = nameTouched = addrTouched = false;
  }

  // ── apply / discard ──
  async function apply() {
    const edits = patchEdits(live, $state.snapshot(draft) as DraftFixture[]);
    try {
      await engine.send({ cmd: 'edit_batch', edits });
      const c = counts;
      msg = { text: `Patch applied: ${c.added} added, ${c.changed} changed, ${c.deleted} deleted. Oops undoes it.`, error: false };
      edited = false;
    } catch (e) {
      msg = { text: (e as Error).message, error: true };
    }
  }
  function discard() { edited = false; msg = null; sel = sel.filter((id) => live.some((f) => f.id === id)); }

  // ── universe map (draft) ──
  const universes = $derived([...new Set([1, universe, ...draft.flatMap((f) => (f.patch ? [f.patch.universe] : []))])].sort((a, b) => a - b));
  const PALETTE = ['#cdbf9a', '#9a86c2', '#6f8fd6', '#c49364', '#6aa9b0', '#7fb383', '#b56a6a', '#a8a8a8'];
  const cells = $derived.by(() => {
    const out: { color: string; title: string; id: number | null }[] = Array.from({ length: 512 }, () => ({ color: '#1d1d1d', title: '', id: null }));
    const typeIds = [...new Set(draft.map((f) => f.fixture_type))];
    for (const f of draft) {
      const p = f.patch;
      if (!p || p.universe !== universe) continue;
      const bad = problems.has(f.id);
      const color = sel.includes(f.id) ? 'var(--sel)' : PALETTE[typeIds.indexOf(f.fixture_type) % PALETTE.length];
      for (let i = 0; i < footprint(types, f) && p.address - 1 + i < 512; i++) {
        const c = out[p.address - 1 + i];
        const clash = c.id !== null;
        out[p.address - 1 + i] = { color: clash || bad && c.id !== null ? 'var(--warn)' : color, title: `${p.address + i}: ${clash ? `${c.id} and ` : ''}${f.id} ${f.name}`, id: f.id };
      }
    }
    return out;
  });
  const used = $derived(cells.filter((c) => c.id !== null).length);
  function mapClick(i: number) {
    const id = cells[i].id;
    if (id !== null) sel = [id];
    else if (selected.length) { addrText = `${universe}.${i + 1}`; repatch(); }
  }
</script>

<div class="patch">
  <div class="main">
    <Window title="Patch" info="{draft.length} fixtures{sel.length ? ` · ${sel.length} selected` : ''}" style="flex:1">
      {#snippet right()}
        <button type="button" class="kind" onclick={() => (sel = sel.length === draft.length ? [] : sorted.map((f) => f.id))}>{sel.length === draft.length && draft.length ? 'None' : 'All'}</button>
      {/snippet}
      <table>
        <thead><tr><th>FID</th><th>Name</th><th>Type</th><th>Mode</th><th>Patch</th><th>Ch</th><th>Groups</th><th></th></tr></thead>
        <tbody>
          {#each sorted as f (f)}
            {@const st = rowState(f)}
            {@const bad = problems.get(f.id)}
            <tr class:hl={sel.includes(f.id)} class:bad={!!bad} onclick={(e) => click(f.id, e)}>
              <td class="m">{f.id}</td><td>{f.name}</td><td>{typeName(f.fixture_type)}</td><td>{f.mode}</td>
              <td class="m">{fmtAddress(f.patch)}</td><td class="m">{footprint(types, f)}</td><td class="dim">{groupsOf(f.id)}</td>
              <td class="st">{#if bad}<span class="err">{bad}</span>{:else if st}<span class="yl">{st}</span>{/if}</td>
            </tr>
          {/each}
          {#each deleted as f (f.id)}
            <tr class="gone"><td class="m">{f.id}</td><td>{f.name}</td><td>{typeName(f.fixture_type)}</td><td>{f.mode}</td><td class="m">{fmtAddress(f.patch)}</td><td></td><td></td><td class="st err">deleted</td></tr>
          {/each}
          {#if !draft.length && !deleted.length}<tr><td colspan="8" class="dim">No fixtures. Add some on the right.</td></tr>{/if}
        </tbody>
      </table>
    </Window>
    <div class="bar">
      <button type="button" class="tile c" class:sel={dirty && !problems.size} disabled={!dirty || problems.size > 0} onclick={apply}>Apply</button>
      <button type="button" class="tile c" disabled={!edited} onclick={discard}>Discard</button>
      {#if dirty}
        <span class="yl">Not applied: {counts.added} new, {counts.changed} changed, {counts.deleted} deleted</span>
        {#if problems.size}<span class="err">· fix {problems.size} problem{problems.size > 1 ? 's' : ''} first</span>{/if}
      {:else if msg}<span class={msg.error ? 'err' : 'pb'}>{msg.text}</span>{/if}
      {#if dirty && msg?.error}<span class="err">{msg.text}</span>{/if}
    </div>
  </div>

  <div class="side">
    <Window title="Universe {universe}" info="{used} of 512 used · tap a free channel to move the selection there">
      {#snippet right()}
        {#each universes as u}<button type="button" class="kind" class:on={u === universe} onclick={() => (universe = u)}>{u}</button>{/each}
        <button type="button" class="kind" onclick={() => (universe = Math.max(...universes) + 1)} aria-label="Next empty universe">+</button>
      {/snippet}
      <div class="map">{#each cells as c, i}<button type="button" style="background:{c.color}" title={c.title || String(i + 1)} aria-label={c.title || `Channel ${i + 1}`} onclick={() => mapClick(i)}></button>{/each}</div>
    </Window>

    <Window title={one ? `Fixture ${one.id}` : selected.length ? `${selected.length} fixtures` : 'Selection'} info={one ? rowState(one) : ''}>
      {#if !selected.length}
        <div class="pad dim">Tap fixtures in the table to edit them. Shift-tap selects a range.</div>
      {:else}
        <div class="form">
          {#if one}
            <label for="p-id">ID</label>
            <input id="p-id" class="m n" bind:value={idText} onchange={setId} onkeydown={(e) => e.key === 'Enter' && setId()} />
            <label for="p-name">Name</label>
            <input id="p-name" value={one.name} oninput={(e) => { touch(); one!.name = e.currentTarget.value; }} spellcheck="false" />
          {/if}
          <label for="p-type">Type</label>
          <select id="p-type" value={selected.every((f) => f.fixture_type === selected[0].fixture_type) ? selected[0].fixture_type : ''} onchange={(e) => setType(selected, e.currentTarget.value)}>
            {#if !selected.every((f) => f.fixture_type === selected[0].fixture_type)}<option value="" disabled>mixed</option>{/if}
            {#each types as t}<option value={t.id}>{t.manufacturer} {t.name}</option>{/each}
          </select>
          {#if selected.every((f) => f.fixture_type === selected[0].fixture_type)}
            <label for="p-mode">Mode</label>
            <select id="p-mode" value={selected.every((f) => f.mode === selected[0].mode) ? selected[0].mode : ''} onchange={(e) => setMode(selected, e.currentTarget.value)}>
              {#if !selected.every((f) => f.mode === selected[0].mode)}<option value="" disabled>mixed</option>{/if}
              {#each modesOf(selected[0].fixture_type) as m}<option value={m.name}>{m.name} ({m.footprint} ch)</option>{/each}
            </select>
          {/if}
          <label for="p-addr">{one ? 'Address' : 'Patch from'}</label>
          <div class="row">
            <input id="p-addr" class="m ad" bind:value={addrText} placeholder="unpatched" spellcheck="false" onkeydown={(e) => e.key === 'Enter' && repatch()} />
            <button type="button" class="tile c sm" onclick={repatch}>Set</button>
            <button type="button" class="tile c sm" onclick={nextFree}>Next free</button>
          </div>
        </div>
        {#if addrErr}<div class="pad err">{addrErr}</div>{/if}
        <div class="btns">
          <button type="button" class="tile c" onclick={unpatch}>Unpatch</button>
          <button type="button" class="tile c del" onclick={remove}>Delete</button>
        </div>
      {/if}
    </Window>

    <Window title="Add fixtures" info="{types.length} types in this show" style="flex:1">
      {#snippet right()}<button type="button" class="kind" class:on={showLib} onclick={() => (showLib = !showLib)}>Import fixture type…</button>{/snippet}
      {#if showLib}<FixtureLibrary onAdded={(id) => { addType = id; showLib = false; }} />{/if}
      <div class="form">
        <label for="a-type">Type</label>
        <select id="a-type" bind:value={addType}>{#each types as t}<option value={t.id}>{t.manufacturer} {t.name}</option>{/each}</select>
        <label for="a-mode">Mode</label>
        <select id="a-mode" bind:value={addMode}>{#each modesOf(addType) as m}<option value={m.name}>{m.name} ({m.footprint} ch)</option>{/each}</select>
        <label for="a-count">Count</label>
        <input id="a-count" class="m n" type="number" min="1" max="512" bind:value={addCount} />
        <label for="a-id">First ID</label>
        <input id="a-id" class="m n" type="number" min="1" bind:value={addId} oninput={() => (idTouched = true)} />
        <label for="a-name">Name</label>
        <input id="a-name" bind:value={addName} oninput={() => (nameTouched = true)} spellcheck="false" />
        <label for="a-addr">Patch at</label>
        <input id="a-addr" class="m ad" bind:value={addAddr} oninput={() => (addrTouched = true)} placeholder="unpatched" spellcheck="false" />
      </div>
      <div class="pad dim">{Math.max(1, addCount)} × {addSize} ch{addCount > 1 ? ', back to back' : ''}; names get numbered when adding several.</div>
      {#if addErr}<div class="pad err">{addErr}</div>{/if}
      <div class="btns"><button type="button" class="tile c wide" disabled={!addType || !addMode} onclick={add}>Add {Math.max(1, addCount)} to patch</button></div>
    </Window>
  </div>
</div>

<style>
  .patch { flex: 1; min-height: 0; display: flex; gap: 2px; }
  .main { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .side { width: 460px; flex: none; display: flex; flex-direction: column; gap: 2px; overflow: auto; }
  tr { cursor: pointer; }
  tr.bad td { background: #2a1616; }
  tr.gone td { color: #6d4b4b; text-decoration: line-through; cursor: default; }
  tr.gone td.st { text-decoration: none; }
  .st { font-size: 11px; }
  .map { display: grid; grid-template-columns: repeat(32, minmax(0, 1fr)); gap: 1px; padding: 6px; }
  .map button { height: 12px; border: 0; padding: 0; border-radius: 0; }
  .kind { height: 20px; padding: 0 7px; border: 1px solid var(--tile-line); background: var(--tile); border-radius: 2px; font-size: 10px; color: #a8a8a8; }
  .kind.on { border-color: var(--sel); color: var(--sel); }
  .bar { display: flex; gap: 2px; align-items: center; background: var(--win); border: 1px solid var(--line); padding: 4px; font-size: 11px; }
  .bar .tile { width: 110px; height: 44px; }
  .bar span { padding-left: 8px; }
  .tile:disabled { opacity: .35; }
  .form { display: grid; grid-template-columns: 80px 1fr; gap: 4px 8px; align-items: center; padding: 8px; font-size: 11px; }
  .form label { color: var(--dim); }
  .row { display: flex; gap: 2px; }
  input, select { height: 34px; background: #0d0d0d; border: 1px solid var(--tile-line); color: var(--bright); border-radius: 2px; padding: 0 6px; font-size: 13px; min-width: 0; }
  input:focus, select:focus { border-color: var(--sel); outline: none; }
  input:disabled { color: var(--dim); }
  .n { width: 90px; } .ad { width: 110px; }
  .sm { height: 34px; padding: 0 10px; font-size: 11px; }
  .btns { display: flex; gap: 2px; padding: 4px 8px 8px; }
  .btns .tile { width: 110px; height: 40px; }
  .btns .wide { width: 200px; }
  .del { color: var(--warn); }
  .pad { padding: 2px 8px 6px; font-size: 11px; }
</style>
