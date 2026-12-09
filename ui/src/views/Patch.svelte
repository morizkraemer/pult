<script lang="ts">
  import { scrollbar } from '../lib/scrollbar';
  import { listSelect, tapSel, type ListSelectOptions } from '../lib/listSelect';
  // Patch, built from the v4 "Patch" board on the mockups canvas: fixture
  // types on the left, the patch table with its function row in the middle,
  // the universe map and the selected fixture on the right.
  // Changes are staged in a draft; Apply sends one edit_batch (all or
  // nothing, Oops undoes it), Discard drops the draft.
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import Window from '../components/Window.svelte';
  import FixtureLibrary from '../components/FixtureLibrary.svelte';
  import type { Fixture } from '../lib/types';
  import { backToBack, changeCount, conflicts, fmtAddress, firstFree, footprint, freeIds, parseAddress, patchEdits, type DraftFixture } from '../lib/patch';
  import { patchDraft } from '../lib/patchDraft.svelte';
  import { cellCount, mainOf } from '../lib/fixtureId';

  const show = $derived(engine.show);
  const types = $derived(show?.fixture_types ?? []);
  const live = $derived(show?.fixtures ?? []);

  // The draft lives in lib/patchDraft so the command line can stage into it.
  const pd = patchDraft;
  $effect(() => { pd.follow($state.snapshot(live) as Fixture[]); });
  const touch = () => { pd.begin(); note = null; };

  let sel = $state<number[]>([]);
  let universe = $state(1);
  let typeSel = $state('');
  let panel = $state<'fixture' | 'add' | 'library'>('fixture');
  let editing = $state<string | null>(null);
  let note = $state<{ text: string; error: boolean } | null>(null);
  const fail = (text: string) => (note = { text, error: true });

  const sorted = $derived([...pd.draft].sort((a, b) => a.id - b.id));
  const problems = $derived(conflicts(types, pd.draft));
  const counts = $derived(changeCount(live, pd.draft));
  const nChanges = $derived(counts.added + counts.changed + counts.deleted);
  const dirty = $derived(pd.edited && nChanges > 0);
  const deleted = $derived(live.filter((f) => !pd.draft.some((d) => d.from === f.id)));
  const selected = $derived(sorted.filter((f) => sel.includes(f.id)));
  const one = $derived(selected.length === 1 ? selected[0] : null);

  const typeOf = (id: string) => types.find((t) => t.id === id);
  const typeName = (id: string) => { const t = typeOf(id); return t ? `${t.manufacturer} ${t.name}`.trim() : id; };
  const modesOf = (id: string) => typeOf(id)?.modes ?? [];
  // Groups holding the fixture or one of its cells.
  const groupsOf = (id: number) => (show?.groups ?? []).filter((g) => g.fixtures.some((x) => mainOf(x) === id)).map((g) => g.name).join(', ');
  const cellsOf = (f: Fixture) => cellCount(modesOf(f.fixture_type).find((m) => m.name === f.mode));
  const universesUsed = $derived(new Set(pd.draft.flatMap((f) => (f.patch ? [f.patch.universe] : []))));
  const rowState = (f: DraftFixture) => {
    const o = live.find((x) => x.id === f.from);
    if (!o) return 'new';
    if (o.id !== f.id) return `was ${o.id}`;
    const { from: _, ...now } = $state.snapshot(f);
    return JSON.stringify(o) !== JSON.stringify(now) ? 'changed' : '';
  };

  // Fixture types column: the selected type feeds Add fixtures and Change type.
  $effect(() => { if (!types.some((t) => t.id === typeSel)) typeSel = types[0]?.id ?? ''; });
  $effect(() => { if (one) typeSel = one.fixture_type; });
  const typeInfo = (id: string) => {
    const t = typeOf(id)!;
    const chs = [...new Set(t.modes.map((m) => m.footprint))].join('/');
    const n = pd.draft.filter((f) => f.fixture_type === id).length;
    const cells = [...new Set(t.modes.map((m) => cellCount(m)).filter((c) => c > 0))].join('/');
    return `${t.modes.length > 1 ? `${t.modes.length} modes · ` : ''}${chs} ch${cells ? ` · ${cells} cells` : ''} · ${n} patched`;
  };

  // Shared list gestures (lib/listSelect): tap selects one fixture, drag a
  // range, Ctrl/Cmd adds, Shift extends; tap a selected row again (or
  // right-click) edits the column that was tapped, for all selected fixtures.
  let anchor: string | null = null;
  const COL_EDIT = ['fid', 'name', 'type', 'mode', 'patch'];
  function editCol(target: Element) {
    const td = target.closest('td');
    const key = td ? COL_EDIT[td.cellIndex] : undefined;
    panel = 'fixture';
    if (key === 'type' || key === 'mode') editing = key;
    else if (key) startEdit(key);
  }
  const rowSel: ListSelectOptions = {
    order: () => sorted.map((f) => String(f.id)),
    tap: (k, m, target) => {
      const r = tapSel(rowSel.order(), { keys: sel.map(String), anchor }, k, m);
      if (r.edit) { editCol(target); return; }
      editing = null; panel = 'fixture';
      sel = r.sel.keys.map(Number); anchor = r.sel.anchor;
    },
    drag: (range, _a, start) => { editing = null; panel = 'fixture'; sel = range.map(Number); anchor = start; },
    edit: (k, target) => {
      if (!sel.includes(Number(k))) { sel = [Number(k)]; anchor = k; }
      editCol(target);
    },
  };

  // ── function row ──
  function unpatch() { if (!selected.length) return fail('Select fixtures first'); touch(); for (const f of selected) f.patch = null; }
  function remove() { if (!selected.length) return fail('Select fixtures first'); touch(); pd.draft = pd.draft.filter((f) => !sel.includes(f.id)); sel = []; }
  function changeType() {
    if (!selected.length) return fail('Select fixtures, then the new type on the left');
    setType(typeSel);
  }
  function repatch() { if (!selected.length) return fail('Select fixtures first'); panel = 'fixture'; startEdit('patch'); }
  async function apply() {
    if (problems.size) return fail(`Fix ${problems.size} problem${problems.size > 1 ? 's' : ''} first (red rows)`);
    try {
      await engine.send({ cmd: 'edit_batch', edits: patchEdits(live, $state.snapshot(pd.draft) as DraftFixture[]) });
      const c = counts;
      note = { text: `Applied: ${c.added} added, ${c.changed} changed, ${c.deleted} deleted. Oops undoes it.`, error: false };
      ui.echo = { text: 'Patch applied', error: false };
      pd.edited = false;
    } catch (e) { fail((e as Error).message); }
  }
  function discard() { pd.edited = false; note = null; editing = null; sel = sel.filter((id) => live.some((f) => f.id === id)); }

  // ── selected fixture tiles ──
  let text = $state('');
  function startEdit(key: string) {
    if (!selected.length) return;
    editing = key;
    text = key === 'fid' ? String(selected[0].id) : key === 'name' ? (one ? one.name : selected[0].name.replace(/\s*\d+$/, ''))
      : key === 'patch' ? (selected[0].patch ? `${selected[0].patch.universe}.${selected[0].patch.address}` : '') : '';
  }
  function commit() {
    const key = editing; editing = null;
    if (key === 'name') {
      touch();
      selected.forEach((f, i) => (f.name = one ? text : `${text.trim()} ${i + 1}`));
    } else if (key === 'fid') {
      const start = parseInt(text);
      if (!(start >= 1)) return fail('IDs start at 1');
      const others = new Set(pd.draft.filter((f) => !sel.includes(f.id)).map((f) => f.id));
      for (let i = 0; i < selected.length; i++) if (others.has(start + i)) return fail(`Fixture ${start + i} already exists`);
      touch();
      const ids = selected.map((_, i) => start + i);
      selected.forEach((f, i) => (f.id = ids[i]));
      sel = ids;
    } else if (key === 'patch') {
      const p = parseAddress(text, universe);
      if (p === undefined) return fail('Type universe.address, like 2.101, or just an address');
      touch();
      if (!p) { for (const f of selected) f.patch = null; return; }
      const at = backToBack(p, selected.map((f) => footprint(types, f)));
      selected.forEach((f, i) => (f.patch = at[i]));
      universe = p.universe;
    }
  }
  function nextFree() {
    const size = selected.reduce((n, f) => n + Math.max(1, footprint(types, f)), 0);
    const a = firstFree(types, pd.draft, universe, size, 1, 1, sel);
    if (a === null) return fail(`No room for ${size} channels in universe ${universe}`);
    text = `${universe}.${a}`; editing = 'patch'; commit();
  }
  function setType(type: string) {
    editing = null; touch();
    const mode = modesOf(type)[0]?.name ?? '';
    for (const f of selected) { f.fixture_type = type; f.mode = mode; }
  }
  function setMode(mode: string) { editing = null; touch(); for (const f of selected) f.mode = mode; }
  // Pan / Tilt invert (MA3 patch columns): tap flips; mixed selections all go on.
  const inv = (k: 'invert_pan' | 'invert_tilt') => mixed(selected.map((f) => !!f[k]));
  function toggleInvert(k: 'invert_pan' | 'invert_tilt') {
    editing = null; touch();
    const on = !(inv(k) ?? false);
    for (const f of selected) { if (on) f[k] = true; else delete f[k]; }
  }
  const keyDown = (e: KeyboardEvent) => { if (e.key === 'Enter') commit(); if (e.key === 'Escape') editing = null; };
  const autofocus = (el: HTMLInputElement) => { el.focus(); el.select(); };

  const range = (ids: number[]) => (ids.length === 1 ? String(ids[0]) : ids.every((x, i) => i === 0 || x === ids[i - 1] + 1) ? `${ids[0]} thru ${ids[ids.length - 1]}` : `${ids.length} fixtures`);
  const patchText = $derived.by(() => {
    const ps = selected.filter((f) => f.patch);
    if (!ps.length) return 'unpatched';
    const first = ps[0].patch!, last = ps[ps.length - 1];
    const end = last.patch!.address + Math.max(1, footprint(types, last)) - 1;
    const sameU = ps.every((f) => f.patch!.universe === first.universe);
    return `${fmtAddress(first)} thru ${sameU ? `${first.universe}.${String(end).padStart(3, '0')}` : '…'}${ps.length < selected.length ? ' (some unpatched)' : ''}`;
  });
  const mixed = <T,>(xs: T[]) => xs.every((x) => x === xs[0]) ? xs[0] : null;
  const selType = $derived(mixed(selected.map((f) => f.fixture_type)));
  const selMode = $derived(mixed(selected.map((f) => f.mode)));

  // ── add fixtures ──
  let addMode = $state('');
  let addCount = $state(1);
  let addId = $state(1);
  let addName = $state('');
  let addAddr = $state('');
  let idTouched = $state(false), nameTouched = $state(false), addrTouched = $state(false);
  $effect(() => { const ms = modesOf(typeSel); if (!ms.some((m) => m.name === addMode)) addMode = ms[0]?.name ?? ''; });
  const addSize = $derived(footprint(types, { fixture_type: typeSel, mode: addMode }));
  $effect(() => { if (!idTouched) addId = freeIds(pd.draft, Math.max(0, ...pd.draft.map((f) => f.id)) + 1, Math.max(1, addCount)); });
  $effect(() => { if (!nameTouched) addName = typeOf(typeSel)?.name ?? ''; });
  $effect(() => {
    if (addrTouched) return;
    // The whole batch in one universe if it fits, else it continues on the next.
    const a = firstFree(types, pd.draft, universe, addSize, Math.max(1, addCount)) ?? firstFree(types, pd.draft, universe, addSize, 1);
    addAddr = a === null ? '' : `${universe}.${a}`;
  });
  function openAdd() { panel = 'add'; editing = null; idTouched = nameTouched = addrTouched = false; }
  function add() {
    const n = Math.max(1, Math.min(512, Math.floor(addCount)));
    const p = parseAddress(addAddr, universe);
    if (p === undefined) return fail('Patch at: universe.address, like 1.1, or empty for unpatched');
    for (let i = 0; i < n; i++) if (pd.draft.some((f) => f.id === addId + i)) return fail(`Fixture ${addId + i} already exists`);
    touch();
    const at = p ? backToBack(p, Array(n).fill(addSize)) : [];
    const made: DraftFixture[] = Array.from({ length: n }, (_, i) => ({
      id: addId + i, name: n > 1 ? `${addName} ${i + 1}` : addName, fixture_type: typeSel, mode: addMode,
      patch: p ? at[i] : null,
    }));
    pd.draft = [...pd.draft, ...made];
    sel = made.map((f) => f.id);
    if (p) universe = p.universe;
    panel = 'fixture';
  }

  // ── fixture types: GDTF import ──
  let fileInput: HTMLInputElement;
  async function importGdtf(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    const bytes = new Uint8Array(await file.arrayBuffer());
    let bin = '';
    for (let i = 0; i < bytes.length; i += 0x8000) bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
    try {
      const r = (await engine.send({ cmd: 'import_gdtf', file_base64: btoa(bin) })) as { fixture_type: string };
      typeSel = r.fixture_type;
      note = { text: `Imported ${file.name}`, error: false };
    } catch (err) { fail(`GDTF import: ${(err as Error).message}`); }
    input.value = '';
  }

  // ── universe map (draft) ──
  const PALETTE = ['#cdbf9a', '#9a86c2', '#6f8fd6', '#c49364', '#6aa9b0', '#7a7a7a', '#7fb383', '#b56a6a'];
  const colorOf = (type: string) => PALETTE[Math.max(0, types.findIndex((t) => t.id === type)) % PALETTE.length];
  const cells = $derived.by(() => {
    const out: { color: string; title: string; id: number | null }[] = Array.from({ length: 512 }, () => ({ color: '#1d1d1d', title: '', id: null }));
    for (const f of pd.draft) {
      const p = f.patch;
      if (!p || p.universe !== universe) continue;
      const color = sel.includes(f.id) ? 'var(--sel)' : colorOf(f.fixture_type);
      for (let i = 0; i < footprint(types, f) && p.address - 1 + i < 512; i++) {
        const c = out[p.address - 1 + i];
        out[p.address - 1 + i] = c.id !== null
          ? { color: 'var(--warn)', title: `${p.address + i}: ${c.id} and ${f.id} overlap`, id: f.id }
          : { color, title: `${p.address + i}: ${f.id} ${f.name}`, id: f.id };
      }
    }
    return out;
  });
  const used = $derived(cells.filter((c) => c.id !== null).length);
  const legend = $derived(types.filter((t) => pd.draft.some((f) => f.fixture_type === t.id && f.patch?.universe === universe)));
  const route = $derived(show?.output.artnet.find((r) => r.universe === universe));
  const artnetLabel = $derived(route ? `Art-Net ${route.port_address >> 8}:${(route.port_address >> 4) & 15}:${route.port_address & 15}` : 'no Art-Net route');
  const lastU = $derived(Math.max(1, ...universesUsed));
  // What the last touched channel holds (there is no hover on touch).
  let mapInfo = $state('');
  function mapClick(i: number) {
    const id = cells[i].id;
    if (id !== null) { sel = [id]; panel = 'fixture'; editing = null; }
    else if (selected.length) { text = `${universe}.${i + 1}`; editing = 'patch'; commit(); }
  }
</script>

<div class="patch">
  <Window title="Fixture types" info="in this show" style="width:280px;flex:none">
    <div class="types">
      {#each types as t (t.id)}
        <button type="button" class="tile" class:sel={t.id === typeSel} onclick={() => (typeSel = t.id)}>
          <span class="l">{t.manufacturer} {t.name}</span><span class="n">{typeInfo(t.id)}</span>
        </button>
      {/each}
      <span style="flex:1"></span>
      <input bind:this={fileInput} type="file" accept=".gdtf" hidden onchange={importGdtf} />
      <button type="button" class="tile c tb" class:sel={panel === 'library'} onclick={() => (panel = panel === 'library' ? 'fixture' : 'library')}>Import from library</button>
      <button type="button" class="tile c tb" onclick={() => fileInput.click()}>Import GDTF</button>
      <button type="button" class="tile c tb emp" disabled title="Not built yet">New type by hand</button>
    </div>
  </Window>

  <Window title="Patch" info="{show?.name ?? ''} · {pd.draft.length} fixtures · {universesUsed.size} universe{universesUsed.size === 1 ? '' : 's'}{dirty ? ` · ${nChanges} change${nChanges > 1 ? 's' : ''} staged` : ''}" style="flex:1">
    {#snippet right()}<span class="yl">■</span><span>selected</span>{/snippet}
    <div class="pt">
      <div class="scroll" use:scrollbar>
        <table>
          <thead><tr><th>FID</th><th>Name</th><th>Type</th><th>Mode</th><th>Patch</th><th>Ch</th><th>Groups</th><th></th></tr></thead>
          <tbody use:listSelect={rowSel}>
            {#each sorted as f (f)}
              {@const st = rowState(f)}
              {@const bad = problems.get(f.id)}
              <tr class:lrn={sel.includes(f.id)} class:bad={!!bad} data-sel={String(f.id)}>
                <td class="m">{f.id}</td><td>{f.name}</td><td>{typeName(f.fixture_type)}</td><td>{f.mode}</td>
                <td class="m">{fmtAddress(f.patch)}</td><td class="m">{footprint(types, f)}</td><td>{groupsOf(f.id)}</td>
                <td class="st">{#if bad}<span class="err">{bad}</span>{:else if st}<span class="yl">{st}</span>{/if}</td>
              </tr>
            {/each}
            {#each deleted as f (f.id)}
              <tr class="gone"><td class="m">{f.id}</td><td>{f.name}</td><td>{typeName(f.fixture_type)}</td><td>{f.mode}</td><td class="m">{fmtAddress(f.patch)}</td><td></td><td></td><td class="st err">deleted</td></tr>
            {/each}
            {#if !pd.draft.length && !deleted.length}<tr><td colspan="8" class="dim">No fixtures yet. Pick a type on the left, then Add fixtures.</td></tr>{/if}
          </tbody>
        </table>
      </div>
      {#if note}<div class="note {note.error ? 'err' : 'pb'}">{note.text}</div>{/if}
      <div class="fn">
        <button type="button" class="tile c" class:sel={panel === 'add'} onclick={openAdd}>Add fixtures</button>
        <button type="button" class="tile c" onclick={repatch}>Repatch</button>
        <button type="button" class="tile c" onclick={unpatch}>Unpatch</button>
        <button type="button" class="tile c" onclick={changeType}>Change type</button>
        <button type="button" class="tile c" onclick={remove}>Delete</button>
        <button type="button" class="tile c" disabled={!pd.edited} onclick={discard}>Discard</button>
        <button type="button" class="tile c" class:sel={dirty} class:bad={dirty && problems.size > 0} disabled={!dirty} onclick={apply}>Apply{dirty ? ` (${nChanges})` : ''}</button>
      </div>
    </div>
  </Window>

  <div class="side" use:scrollbar>
    <Window title="Universe {universe}" info="{used} of 512 used{mapInfo ? ` · ${mapInfo}` : ''}">
      {#snippet right()}
        <button type="button" class="kind" disabled={universe <= 1} onclick={() => universe--} aria-label="Previous universe">‹</button>
        <button type="button" class="kind" disabled={universe > lastU} onclick={() => universe++} aria-label="Next universe">›</button>
        <span>{artnetLabel}</span>
      {/snippet}
      <div class="map">{#each cells as c, i}<button type="button" style="background:{c.color}" aria-label={c.title || `Channel ${i + 1}`}
        onpointerdown={() => (mapInfo = c.title || `${universe}.${i + 1} free`)} onclick={() => mapClick(i)}></button>{/each}</div>
      <div class="legend">
        {#each legend as t (t.id)}<span><i style="background:{colorOf(t.id)}"></i>{t.name}</span>{/each}
        <span><i style="background:var(--sel)"></i>selected</span>
        {#if problems.size}<span><i style="background:var(--warn)"></i>overlap</span>{/if}
      </div>
    </Window>

    {#if panel === 'library'}
      <Window title="Import fixture type" info="local library, Pult library, Open Fixture Library, GDTF Share" style="flex:1">
        {#snippet right()}<button type="button" class="kind" onclick={() => (panel = 'fixture')}>Close</button>{/snippet}
        <FixtureLibrary onAdded={(id) => { typeSel = id; openAdd(); }} />
      </Window>
    {:else if panel === 'add'}
      <Window title="Add fixtures" info={typeName(typeSel)} style="flex:1">
        <div class="tiles">
          <div class="tile ed"><span class="n">TYPE</span><span class="l">{typeOf(typeSel)?.name ?? 'pick one on the left'}</span></div>
          <label class="tile ed"><span class="n">MODE</span>
            <select bind:value={addMode}>{#each modesOf(typeSel) as m}<option value={m.name}>{m.name} · {m.footprint} ch</option>{/each}</select></label>
          <label class="tile ed"><span class="n">COUNT</span><input class="m" type="number" min="1" max="512" bind:value={addCount} /></label>
          <label class="tile ed"><span class="n">FIRST FID</span><input class="m" type="number" min="1" bind:value={addId} oninput={() => (idTouched = true)} /></label>
          <label class="tile ed"><span class="n">NAME</span><input bind:value={addName} oninput={() => (nameTouched = true)} spellcheck="false" /></label>
          <label class="tile ed"><span class="n">PATCH AT</span><input class="m" bind:value={addAddr} oninput={() => (addrTouched = true)} placeholder="unpatched" spellcheck="false" /></label>
        </div>
        <div class="acts">
          <button type="button" class="tile c sel" disabled={!typeSel || !addMode} onclick={add}>Add {Math.max(1, addCount)} fixture{addCount > 1 ? 's' : ''}</button>
          <button type="button" class="tile c" onclick={() => (panel = 'fixture')}>Cancel</button>
        </div>
        <div class="help">{Math.max(1, addCount)} × {addSize} ch{addCount > 1 ? ', patched back to back and numbered by name' : ''}. Pick another type on the left to change it.</div>
      </Window>
    {:else}
      <Window title={one ? `Fixture ${one.id}` : selected.length ? `${selected.length} fixtures` : 'Fixture'} info={one ? `${one.name} · ${typeName(one.fixture_type)}${rowState(one) ? ` · ${rowState(one)}` : ''}` : ''} style="flex:1">
        {#if selected.length}
          <div class="tiles">
            {@render field('fid', 'FID', range(selected.map((f) => f.id)))}
            {@render field('name', 'NAME', one ? one.name : `${selected[0].name.replace(/\s*\d+$/, '')} 1…${selected.length}`)}
            {@render field('patch', 'PATCH', patchText)}
            {#if editing === 'type'}
              <label class="tile ed on"><span class="n">TYPE</span>
                <select value={selType ?? ''} onchange={(e) => setType(e.currentTarget.value)} onblur={() => (editing = null)}>
                  {#if !selType}<option value="" disabled>mixed</option>{/if}
                  {#each types as t}<option value={t.id}>{t.manufacturer} {t.name}</option>{/each}
                </select></label>
            {:else}
              <button type="button" class="tile" onclick={() => (editing = 'type')}><span class="n">TYPE</span><span class="l">{selType ? typeOf(selType)?.name ?? selType : 'mixed'}</span></button>
            {/if}
            {#if editing === 'mode' && selType}
              <label class="tile ed on"><span class="n">MODE</span>
                <select value={selMode ?? ''} onchange={(e) => setMode(e.currentTarget.value)} onblur={() => (editing = null)}>
                  {#if !selMode}<option value="" disabled>mixed</option>{/if}
                  {#each modesOf(selType) as m}<option value={m.name}>{m.name} · {m.footprint} ch</option>{/each}
                </select></label>
            {:else}
              <button type="button" class="tile" disabled={!selType} onclick={() => (editing = 'mode')}><span class="n">MODE</span><span class="l">{selMode ? `${selMode} · ${footprint(types, selected[0])} ch` : 'mixed'}</span></button>
            {/if}
            <div class="tile ro"><span class="n">GROUPS</span><span class="l">{one ? groupsOf(one.id) || '–' : '…'}</span></div>
            {#each [['invert_pan', 'PAN INVERT'], ['invert_tilt', 'TILT INVERT']] as const as [k, label]}
              {@const v = inv(k)}
              <button type="button" class="tile" class:sel={v === true} onclick={() => toggleInvert(k)}><span class="n">{label}</span><span class="l">{v === null ? 'mixed' : v ? 'Yes' : 'No'}</span></button>
            {/each}
            {#if one && cellsOf(one)}
              <div class="tile ro"><span class="n">CELLS</span><span class="l">{cellsOf(one)} · {one.id}.1 thru {one.id}.{cellsOf(one)}</span></div>
            {/if}
            {#if one?.position}
              <div class="tile ro"><span class="n">STAGE POSITION</span><span class="l">x {one.position[0].toFixed(1)} · y {one.position[1].toFixed(1)}</span></div>
            {/if}
          </div>
          {#if editing === 'patch'}
            <div class="acts"><button type="button" class="tile c" onmousedown={(e) => e.preventDefault()} onclick={nextFree}>Next free in universe {universe}</button></div>
          {/if}
        {:else}
          <div class="help">Tap fixtures in the table to see and change them (shift-tap for a range). Tap a value to edit it; with several fixtures, FID and Patch count up and patch back to back.</div>
        {/if}
        <div class="help">Patch changes are staged until you press Apply, so a typo never blacks out the rig. Tap a free channel in the map to patch the selection there.</div>
      </Window>
    {/if}
  </div>
</div>

{#snippet field(key: string, label: string, value: string)}
  {#if editing === key}
    <label class="tile ed on"><span class="n">{label}</span>
      <input class={key === 'name' ? '' : 'm'} bind:value={text} use:autofocus onkeydown={keyDown} onblur={() => editing === key && commit()} spellcheck="false"
        placeholder={key === 'patch' ? 'universe.address, empty = unpatch' : ''} /></label>
  {:else}
    <button type="button" class="tile" onclick={() => startEdit(key)}><span class="n">{label}</span><span class="l">{value}</span></button>
  {/if}
{/snippet}

<style>
  .patch { flex: 1; min-height: 0; display: flex; gap: 2px; }
  .side { width: 452px; flex: none; display: flex; flex-direction: column; gap: 2px; min-height: 0; }
  .types { height: 100%; display: flex; flex-direction: column; gap: 2px; padding: 3px; box-sizing: border-box; }
  .types .tile { height: 52px; flex: none; }
  .types .tile .l { font-size: 12px; }
  .types .tb { height: 46px; }
  .pt { height: 100%; display: flex; flex-direction: column; }
  .scroll { flex: 1; min-height: 0; overflow: auto; }
  tr { cursor: pointer; }
  tr.lrn td { background: var(--sel-bg); color: var(--sel); }
  tr.bad td { background: #2a1616; }
  tr.gone td { color: #6d4b4b; text-decoration: line-through; cursor: default; }
  tr.gone td.st { text-decoration: none; }
  .st { font-size: 11px; }
  .fn { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); gap: 2px; padding: 3px; flex: none; }
  .fn .tile { height: 46px; }
  .tile:disabled { opacity: .4; }
  .tile.bad { border-color: var(--warn); color: var(--warn); background: #2a1616; }
  .note { padding: 4px 8px; font-size: 11px; flex: none; }
  .map { display: grid; grid-template-columns: repeat(32, minmax(0, 1fr)); gap: 1px; padding: 6px; }
  .map button { height: 11px; border: 0; padding: 0; border-radius: 0; }
  @media (any-pointer: coarse) { .map button { height: 22px; } }
  .legend { display: flex; flex-wrap: wrap; gap: 4px 12px; padding: 0 8px 8px; font-size: 11px; color: #a8a8a8; }
  .legend span { display: flex; align-items: center; gap: 5px; }
  .legend i { width: 10px; height: 10px; display: inline-block; }
  .kind { height: var(--chip-h); min-width: var(--chip-h); padding: 0 8px; border: 1px solid var(--tile-line); background: var(--tile); border-radius: 2px; font-size: 11px; color: #a8a8a8; }
  .kind:disabled { opacity: .35; }
  .tiles { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 2px; padding: 3px; }
  .tiles .tile { height: 50px; }
  .tile.ro { opacity: .8; }
  .tile.ed { cursor: text; }
  .tile.on { border-color: var(--sel-line); background: var(--sel-bg); }
  .tile.ed input, .tile.ed select { width: 100%; min-width: 0; height: 24px; background: #0d0d0d; border: 1px solid var(--tile-line); color: var(--bright); border-radius: 2px; padding: 0 4px; font-size: 12px; box-sizing: border-box; }
  .tile.ed input:focus, .tile.ed select:focus { border-color: var(--sel-edge); outline: none; }
  .acts { display: flex; gap: 2px; padding: 0 3px 3px; }
  .acts .tile { height: 46px; flex: 1; }
  .help { padding: 6px 10px; font-size: 11px; line-height: 1.5; color: #a8a8a8; }
</style>
