<script lang="ts">
  import Select from '../components/Select.svelte';
  import { scrollbar } from '../lib/scrollbar';
  import { listSelect, tapSel, type ListSelectOptions } from '../lib/listSelect';
  // Patch, built from the v4 "Patch" board on the mockups canvas, rearranged:
  // on the left a third for the types, the creator or the selected fixtures (parameters
  // and curves as tabs), on the right the fixtures as a list or as a full-height universe diagram (tabs, Moriz 31 Dec).
  // Changes are staged in a draft; Apply sends one edit_batch (all or
  // nothing, Oops undoes it), Discard drops the draft.
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import FixtureLibrary from '../components/FixtureLibrary.svelte';
  import type { Fixture } from '../lib/types';
  import { thru } from '../lib/stage3d/geo';
  import { backToBack, blockOf, changeCount, clampMove, conflicts, fmtAddress, firstFree, footprint, freeIds, parseAddress, patchEdits, typeInUse, type DraftFixture } from '../lib/patch';
  import { tick } from 'svelte';
  import { addressRequest, advance, calc } from '../lib/calc.svelte';
  import { startDrag } from '../lib/drag';
  import { patchDraft } from '../lib/patchDraft.svelte';
  import { SHORT } from '../lib/attributes';
  import { cellCount, mainOf } from '../lib/fixtureId';
  import { applyCurve, curveOf, curvePath, isMonotonic, SHAPES } from '../lib/dmxCurve';
  import type { CurveShape, DmxCurve } from '../lib/types';
  import { presetAddress } from '../lib/types';
  import { valueText } from '../lib/channels';
  import Icon from '../components/Icon.svelte';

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
  type PanelId = 'fixture' | 'params' | 'curves';
  const TABS: { id: PanelId; name: string }[] = [
    { id: 'fixture', name: 'Fixtures' }, { id: 'params', name: 'Parameter list' }, { id: 'curves', name: 'DMX curves' },
  ];
  const openPanel = (id: PanelId) => { panel = id; editing = null; };
  // The left side is one place for three things (Moriz, 27 Dec): the type list,
  // which a tap on a type turns into the creator for new fixtures, and the
  // details of the selected fixtures. `changing` = the type list is up to give
  // the selected fixtures another type.
  let creating = $state(false);
  let changing = $state(false);
  let typeQuery = $state(''); // the library search survives going to the creator and back
  let panel = $state<PanelId>('fixture');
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
  // Sub-fixtures fold under their fixture (MA3 patch hierarchy): an arrow
  // left of the name unfolds one row per cell with the cell's own address
  // and channel count. Folded by default; cell rows are read only.
  let unfolded = $state(new Set<number>());
  const flipCells = (id: number) => { const s = new Set(unfolded); if (s.has(id)) s.delete(id); else s.add(id); unfolded = s; };
  function cellRows(f: Fixture) {
    const m = modesOf(f.fixture_type).find((x) => x.name === f.mode);
    const n = cellCount(m);
    return Array.from({ length: n }, (_, i) => {
      // Reverse cells: cell 1 sits on the last cell's channels.
      const own = f.reverse_cells ? n - i : i + 1;
      const chs = (m?.channels ?? []).filter((c) => c.cell === own);
      const offs = chs.flatMap((c) => (c.fine !== undefined ? [c.offset, c.fine] : [c.offset]));
      const first = offs.length ? Math.min(...offs) : 0;
      const addr = f.patch && offs.length ? { universe: f.patch.universe, address: f.patch.address + first } : null;
      return { id: `${f.id}.${i + 1}`, name: `${f.name} ${i + 1}`, addr, ch: offs.length };
    });
  }
  const universesUsed = $derived(new Set(pd.draft.flatMap((f) => (f.patch ? [f.patch.universe] : []))));
  const rowState = (f: DraftFixture) => {
    const o = live.find((x) => x.id === f.from);
    if (!o) return 'new';
    if (o.id !== f.id) return `was ${o.id}`;
    const { from: _, ...now } = $state.snapshot(f);
    return JSON.stringify(o) !== JSON.stringify(now) ? 'changed' : '';
  };
  const who = $derived(one ? `Fixture ${one.id} · ${one.name}${rowState(one) ? ` · ${rowState(one)}` : ''}` : selected.length ? `${selected.length} fixtures` : '');
  /** The creator is up: Add would put the previewed block in. */
  const adding = $derived(panel === 'fixture' && creating && !selected.length);
  const listing = $derived(changing || (!selected.length && !creating));
  $effect(() => { if (panel !== 'fixture' || !selected.length) changing = false; });
  function pickType(id: string) {
    if (changing) { setType(id); changing = false; return; }
    typeSel = id; resetAdd();
    creating = true;
  }

  // The type for new fixtures.
  $effect(() => { if (!types.some((t) => t.id === typeSel)) typeSel = types[0]?.id ?? ''; });
  $effect(() => { if (one) typeSel = one.fixture_type; });
  const typeInfo = (id: string) => {
    const t = typeOf(id)!;
    const chs = [...new Set(t.modes.map((m) => m.footprint))].join('/');
    const cells = [...new Set(t.modes.map((m) => cellCount(m)).filter((c) => c > 0))].join('/');
    return `${t.modes.length > 1 ? `${t.modes.length} modes · ` : ''}${chs} ch${cells ? ` · ${cells} cells` : ''}`;
  };

  // Shared list gestures (lib/listSelect): tap selects one fixture, drag a
  // range, Ctrl/Cmd adds, Shift extends; tap a selected row again (or
  // right-click) edits the column that was tapped, for all selected fixtures.
  let anchor: string | null = null;
  const COL_EDIT = ['fid', 'name', 'type', 'mode', 'patch', '', '', 'params', '', 'position.0', 'rotation.0'];
  function editCol(target: Element) {
    const td = target.closest('td');
    const key = td ? COL_EDIT[td.cellIndex] : undefined;
    if (key === 'params') { panel = 'params'; editing = null; return; }
    panel = 'fixture';
    if (key === 'type') changeType();
    else if (key === 'mode') editing = key;
    else if (key) startEdit(key);
  }
  const rowSel: ListSelectOptions = {
    order: () => sorted.map((f) => String(f.id)),
    tap: (k, m, target) => {
      const r = tapSel(rowSel.order(), { keys: sel.map(String), anchor }, k, m);
      if (r.edit) { editCol(target); return; }
      editing = null; if (panel !== 'curves' && panel !== 'params') panel = 'fixture';
      sel = r.sel.keys.map(Number); anchor = r.sel.anchor;
    },
    mark: () => { const s = sel, a = anchor; return () => { sel = s; anchor = a; }; },
    drag: (range, _a, start) => { editing = null; if (panel !== 'curves' && panel !== 'params') panel = 'fixture'; sel = range.map(Number); anchor = start; },
    edit: (k, target) => {
      if (!sel.includes(Number(k))) { sel = [Number(k)]; anchor = k; }
      editCol(target);
    },
  };

  // ── function row ──
  function unpatch() { if (!selected.length) return fail('Select fixtures first'); touch(); for (const f of selected) f.patch = null; }
  function remove() { if (!selected.length) return fail('Select fixtures first'); touch(); pd.draft = pd.draft.filter((f) => !sel.includes(f.id)); sel = []; }
  function changeType() {
    if (!selected.length) return fail('Select fixtures first');
    panel = 'fixture'; editing = null; changing = true; typeQuery = '';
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
  // Numbers (FID, address) open the calculator like everywhere else; only the name is typed in place.
  let text = $state('');
  /** What the field showed when it opened: a click away with it unchanged stores nothing
   *  (else a click on Name with several fixtures selected renames them all). */
  let textWas = '';
  let workEl: HTMLElement | undefined = $state();
  async function startEdit(key: string) {
    if (!selected.length) return;
    if (key === 'name') {
      editing = key;
      textWas = text = one ? one.name : selected[0].name.replace(/\s*\d+$/, '');
      return;
    }
    editing = null; changing = false;
    await tick(); // its row may only just have come up
    const anchor = workEl?.querySelector(`[data-field="${key}"]`)?.getBoundingClientRect();
    if (!selected.length) return;
    if (key === 'fid') calc.open({ title: one ? 'FID' : 'First FID', context: who, value: selected[0].id, min: 1, integer: true, anchor, apply: setIds });
    else if (key === 'patch') calc.open(addressRequest({
      title: 'Patch', context: who, anchor, apply: setPatch, text: selected[0].patch ? fmtAddress(selected[0].patch) : '',
      specials: [{ label: 'Next free', run: nextFree }],
    }));
    else if (/^(position|rotation)\./.test(key)) {
      const row = key.startsWith('p') ? 'position' : 'rotation', i = Number(key.at(-1)), far = row === 'position' ? 100 : 360;
      calc.open({ title: `${row === 'position' ? 'Pos' : 'Rot'} ${'XYZ'[i]}`, context: who, unit: row === 'position' ? 'm' : '°', value: Math.round((selected[0][row]?.[i] ?? 0) * 100) / 100, min: -far, max: far, thru: !one, anchor,
        apply: (a, b) => setPlace(row, i, thru(a, b ?? a, selected.length)),
        specials: selected.some((f) => f.position) ? [{ label: 'Off the stage', run: () => { touch(); for (const f of selected) { delete f.position; delete f.rotation; } } }] : undefined });
    }
  }
  /** MA3 Pos / Rot columns: where fixtures hang in the 3D window. The first number typed places a fixture, 4 m up. */
  function setPlace(row: 'position' | 'rotation', i: number, to: number[]) {
    touch();
    selected.forEach((f, k) => {
      f.position ??= [0, 0, 4];
      const v = [...(f[row] ?? [0, 0, 0])] as [number, number, number];
      v[i] = to[k];
      if (row === 'position' || v.some((x) => x)) f[row] = v; else delete f.rotation;
    });
  }
  const placeText = (v: number[] | undefined) => v?.map((x) => String(Math.round(x * 100) / 100)).join(' / ') ?? '';
  function placeOf(row: 'position' | 'rotation', i: number): string {
    const v = selected.map((f) => (f.position ? String(Math.round((f[row]?.[i] ?? 0) * 100) / 100) : '–'));
    return v.every((x) => x === v[0]) ? v[0] : `${v[0]}…${v[v.length - 1]}`;
  }
  function setName() {
    editing = null; touch();
    selected.forEach((f, i) => (f.name = one ? text : `${text.trim()} ${i + 1}`));
  }
  function setIds(start: number) {
    const others = new Set(pd.draft.filter((f) => !sel.includes(f.id)).map((f) => f.id));
    for (let i = 0; i < selected.length; i++) if (others.has(start + i)) return fail(`Fixture ${start + i} already exists`);
    touch();
    const ids = selected.map((_, i) => start + i);
    selected.forEach((f, i) => (f.id = ids[i]));
    sel = ids;
  }
  function setPatch(address: string) {
    const p = parseAddress(address, universe);
    if (p === undefined) return fail('Type universe.address, like 2.101, or just an address');
    touch();
    if (!p) { for (const f of selected) f.patch = null; return; }
    const at = backToBack(p, selected.map((f) => footprint(types, f)));
    selected.forEach((f, i) => (f.patch = at[i]));
    universe = p.universe;
  }
  function nextFree() {
    const size = selected.reduce((n, f) => n + Math.max(1, footprint(types, f)), 0);
    const a = firstFree(types, pd.draft, universe, size, 1, 1, sel);
    if (a === null) return fail(`No room for ${size} channels in universe ${universe}`);
    setPatch(`${universe}.${a}`);
  }
  function setType(type: string) {
    editing = null; touch();
    const mode = modesOf(type)[0]?.name ?? '';
    for (const f of selected) { f.fixture_type = type; f.mode = mode; }
  }
  function setMode(mode: string) { editing = null; touch(); for (const f of selected) f.mode = mode; }
  // Pan / Tilt invert (MA3 patch columns) and Reverse cells (Pult): tap
  // flips; mixed selections all go on.
  type Flip = 'invert_pan' | 'invert_tilt' | 'reverse_cells';
  const inv = (k: Flip) => mixed(selected.map((f) => !!f[k]));
  function toggleInvert(k: Flip) {
    editing = null; touch();
    const on = !(inv(k) ?? false);
    for (const f of selected) { if (on) f[k] = true; else delete f[k]; }
  }
  const keyDown = (e: KeyboardEvent) => { if (e.key === 'Enter') setName(); if (e.key === 'Escape') editing = null; };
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
  // The rest of what a fixture can have: only what the picked mode has channels for.
  let addFlips = $state<Partial<Record<Flip, true>>>({});
  let addCurve = $state(''); // curve id, '' = the type's own
  const addModeDef = $derived(modesOf(typeSel).find((m) => m.name === addMode));
  const has = (m: typeof addModeDef, attr: string) => !!m?.channels.some((c) => c.attribute === attr);
  /** Which of the flips a mode has any use for. */
  const canFlip = (m: typeof addModeDef, k: Flip) => (k === 'reverse_cells' ? cellCount(m) > 0 : has(m, k === 'invert_pan' ? 'Pan' : 'Tilt'));
  const addDims = $derived(!!addModeDef?.virtual_dimmer || has(addModeDef, 'Dimmer'));
  function resetAdd() { idTouched = nameTouched = addrTouched = false; addFlips = {}; addCurve = ''; }
  const addSize = $derived(footprint(types, { fixture_type: typeSel, mode: addMode }));
  $effect(() => { if (!idTouched) addId = freeIds(pd.draft, Math.max(0, ...pd.draft.map((f) => f.id)) + 1, Math.max(1, addCount)); });
  $effect(() => { if (!nameTouched) addName = typeOf(typeSel)?.name ?? ''; });
  $effect(() => {
    if (addrTouched) return;
    // The whole batch in one universe if it fits, else it continues on the next.
    const a = firstFree(types, pd.draft, universe, addSize, Math.max(1, addCount)) ?? firstFree(types, pd.draft, universe, addSize, 1);
    addAddr = a === null ? '' : `${universe}.${a}`;
  });
  /** Back to the type list, where new fixtures start. */
  function startNew() { sel = []; panel = 'fixture'; editing = null; creating = changing = false; }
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
      ...Object.fromEntries((Object.keys(addFlips) as Flip[]).filter((k) => canFlip(addModeDef, k)).map((k) => [k, true])),
      ...(addDims && addCurve ? { dmx_curves: { Dimmer: +addCurve } } : {}),
    }));
    pd.draft = [...pd.draft, ...made];
    sel = made.map((f) => f.id); creating = false; typeQuery = '';
    if (p) universe = p.universe;
    resetAdd();
  }

  /** Takes a type out of the show (not out of the library). At once, like the imports; Oops undoes it. */
  async function removeType(id: string) {
    const name = typeName(id);
    const used = typeInUse(live, pd.draft, id);
    if (used) return fail(`${name}: ${used}`);
    try {
      await engine.send({ cmd: 'edit', op: 'delete_fixture_type', id });
      note = { text: `Removed ${name} from the show. Oops undoes it.`, error: false };
    } catch (e) { fail((e as Error).message); }
  }

  // ── universe diagram (draft) ──
  // The Diagram tab: 32 channels a row (16 in a narrow window), over the full height.
  let shown = $state<'list' | 'diagram'>('list');
  let mapW = $state(0), mapH = $state(0);
  const COLS = $derived(mapW && mapW < 640 ? 16 : 32), ROWS = $derived(512 / COLS);
  const rowH = $derived(Math.max(28, Math.floor((mapH - 12 - (ROWS - 1) * 3) / ROWS)));
  function showTab(t: 'list' | 'diagram') {
    shown = t; hoverId = null;
    if (t === 'list' && sel.length) void tick().then(() => showRow(sel[0]));
  }
  const PALETTE = ['#cdbf9a', '#9a86c2', '#6f8fd6', '#c49364', '#6aa9b0', '#7a7a7a', '#7fb383', '#b56a6a'];
  const colorOf = (type: string) => PALETTE[Math.max(0, types.findIndex((t) => t.id === type)) % PALETTE.length];
  // Yellow = what Apply will change (Moriz): bright for the block in hand (the
  // new fixtures while adding, else the selection), darker for the rest of
  // what is staged.
  const STAGED = '#8f7a35';
  type MapCell = { color: string; title: string; id: number | null; isNew: boolean; fid: number | null; label: string; attr: string; join: boolean };
  /** Where Add would put the new fixtures right now. */
  const preview = $derived.by(() => {
    const p = adding && addSize ? parseAddress(addAddr, universe) : null;
    return p ? backToBack(p, Array(Math.max(1, Math.min(512, Math.floor(addCount) || 1))).fill(addSize)) : [];
  });
  /** What each channel of a mode does, in short: Dim, Pan, … ; the second channel of a 16 bit pair is "fine". */
  const attrsOf = (type: string, mode: string) => {
    const out: string[] = [];
    for (const ch of modesOf(type).find((m) => m.name === mode)?.channels ?? []) {
      out[ch.offset] = SHORT[ch.attribute] ?? ch.attribute;
      if (ch.fine !== undefined) out[ch.fine] = 'fine';
    }
    return out;
  };
  const cells = $derived.by(() => {
    const addAttrs = preview.length && addModeDef ? attrsOf(typeSel, addModeDef.name) : [];
    const out: MapCell[] = Array.from({ length: 512 }, () => ({ color: '#1d1d1d', title: '', id: null, isNew: false, fid: null, label: '', attr: '', join: false }));
    for (const f of pd.draft) {
      const p = f.patch;
      if (!p || p.universe !== universe) continue;
      const color = sel.includes(f.id) ? 'var(--sel)' : rowState(f) ? STAGED : colorOf(f.fixture_type), attrs = attrsOf(f.fixture_type, f.mode);
      for (let i = 0; i < footprint(types, f) && p.address - 1 + i < 512; i++) {
        const c = out[p.address - 1 + i];
        out[p.address - 1 + i] = c.id !== null
          ? { ...c, color: 'var(--warn)', title: `${p.address + i}: ${c.id} and ${f.id} overlap`, id: f.id, fid: f.id, label: i === 0 ? String(f.id) : '' }
          : { ...c, fid: f.id, label: i === 0 ? String(f.id) : '', color, title: `${p.address + i}: ${f.id} ${f.name}`, id: f.id, attr: attrs[i] ?? '' };
      }
    }
    preview.forEach((p, k) => {
      if (p.universe !== universe) return;
      for (let i = 0; i < addSize && p.address - 1 + i < 512; i++) {
        const c = out[p.address - 1 + i];
        out[p.address - 1 + i] = {
          color: c.id !== null ? 'var(--warn)' : 'var(--sel)', id: c.id, isNew: true, fid: addId + k, label: i === 0 ? String(addId + k) : '', attr: addAttrs[i] ?? '', join: false,
          title: c.id !== null ? `${p.address + i}: new ${addId + k} overlaps ${c.id}` : `${p.address + i}: new ${addId + k}`,
        };
      }
    });
    // One bar per fixture: its channels run together, a gap shows where the next one starts.
    out.forEach((c, i) => { const n = out[i + 1]; c.join = c.fid !== null && i % COLS < COLS - 1 && n?.fid === c.fid && n.isNew === c.isNew; });
    // A bar's name: on its first channel, and again where it runs on in the next row.
    out.forEach((c, i) => { if (c.fid !== null && !c.label && i % COLS === 0) c.label = String(c.fid); });
    return out;
  });
  /** Channels the bar has in this row, from channel i on: the room its name has. */
  const runFrom = (i: number) => { let n = 1; while (cells[i + n - 1].join) n++; return n; };
  const nameOf = (c: MapCell) => (c.isNew ? '' : pd.draft.find((f) => f.id === c.fid)?.name ?? '');
  const hasStaged = $derived(cells.some((c) => c.color === STAGED));
  const hasOverlap = $derived(cells.some((c) => c.color === 'var(--warn)'));
  const used = $derived(cells.filter((c) => c.id !== null).length);
  const route = $derived(show?.output.artnet.find((r) => r.universe === universe));
  const artnetLabel = $derived(route ? `Art-Net ${route.port_address >> 8}:${(route.port_address >> 4) & 15}:${route.port_address & 15}` : 'no Art-Net route');
  const lastU = $derived(Math.max(1, ...universesUsed));
  // What the last touched channel holds (there is no hover on touch).
  let mapInfo = $state('');
  // Mouse over a patched block: its row lights up in the list (scrolled in if needed).
  let hoverId = $state<number | null>(null);
  let listEl: HTMLDivElement | undefined = $state();
  function showRow(id: number) {
    const row = listEl?.querySelector<HTMLElement>(`tr[data-sel="${id}"]`);
    if (!listEl || !row) return;
    const box = listEl.getBoundingClientRect(), r = row.getBoundingClientRect(), head = listEl.querySelector('thead')?.getBoundingClientRect().height ?? 0;
    if (r.top < box.top + head) listEl.scrollTop -= box.top + head - r.top;
    else if (r.bottom > box.bottom) listEl.scrollTop += r.bottom - box.bottom;
  }
  function mapHover(e: PointerEvent, i: number) {
    if (e.pointerType !== 'mouse' || cells[i].id === hoverId) return;
    hoverId = cells[i].id;
    if (hoverId !== null) showRow(hoverId);
  }
  /** Tap: a fixture's channel selects it (or takes it out again) and brings it up; a free one is the start address while adding, else the selection is patched to it. */
  function mapClick(i: number) {
    const id = cells[i].id;
    if (id !== null) {
      editing = null; anchor = String(id); showRow(id);
      const again = lastTap?.id === id && performance.now() - lastTap.t < 400 ? lastTap : null;
      if (again) {
        // Double tap: the whole block joins the selection, or leaves it when all of it was in.
        const block = blockOf(types, pd.draft, id);
        sel = block.every((x) => again.before.includes(x)) ? again.before.filter((x) => !block.includes(x)) : [...new Set([...again.before, ...block])];
        lastTap = null;
        return;
      }
      // Like the Fixture sheet: a tap adds the fixture to the selection or takes it out.
      lastTap = { id, before: sel, t: performance.now() };
      sel = sel.includes(id) ? sel.filter((x) => x !== id) : [...sel, id];
    }
    else if (adding) setAddAt(i + 1);
    else if (selected.length && panel === 'fixture') { editing = null; setPatch(`${universe}.${i + 1}`); }
  }
  let lastTap: { id: number; before: number[]; t: number } | null = null;
  function setAddAt(address: number) { addAddr = `${universe}.${address}`; addrTouched = true; note = null; }

  // Drag in the map: the new block while adding, else the fixture under the
  // finger (with the whole selection when it is selected). Only the draft
  // moves, so nothing goes out before Apply. Dropping on used channels is
  // allowed and shows red, like typing a taken address.
  let mapEl: HTMLDivElement | undefined = $state();
  /** Channel index under the pointer, held inside the map. */
  function channelAt(e: PointerEvent) {
    const a = mapEl!.firstElementChild!.getBoundingClientRect(), z = mapEl!.lastElementChild!.getBoundingClientRect();
    const at = (v: number, lo: number, hi: number, n: number) => Math.max(0, Math.min(n - 1, Math.floor(((v - lo) / (hi - lo)) * n)));
    return at(e.clientY, a.top, z.bottom, ROWS) * COLS + at(e.clientX, a.left, z.right, COLS);
  }
  function mapDown(e: PointerEvent, i: number) {
    if (e.button !== 0) return;
    const c = cells[i];
    mapInfo = c.title || `${universe}.${i + 1} free`;
    // Free channel: a tap only, and a finger can still scroll from here.
    if (!c.isNew && c.id === null) return;
    const u = universe;
    let spans: { address: number; size: number }[];
    let put: (delta: number) => void;
    const newAt = c.isNew ? preview[0] : null;
    if (newAt) {
      if (newAt.universe !== u) return;
      spans = preview.filter((p) => p.universe === u).map((p) => ({ address: p.address, size: addSize }));
      put = (d) => { setAddAt(newAt.address + d); mapInfo = `new at ${fmtAddress({ universe: u, address: newAt.address + d })}`; };
    } else {
      const ids = sel.includes(c.id!) ? [...sel] : [c.id!];
      const moving = pd.draft.filter((f) => ids.includes(f.id) && f.patch?.universe === u).map((f) => ({ id: f.id, address: f.patch!.address, size: footprint(types, f) }));
      spans = moving;
      put = (d) => {
        touch(); editing = null;
        for (const f of pd.draft) { const m = moving.find((x) => x.id === f.id); if (m) f.patch = { universe: u, address: m.address + d }; }
        const first = moving.find((x) => x.id === c.id)!;
        mapInfo = `${c.id} at ${fmtAddress({ universe: u, address: first.address + d })}`;
      };
    }
    const slop = e.pointerType === 'mouse' ? 4 : 10;
    let moved = false, last = 0;
    startDrag(mapEl!, e, {
      move: (m) => {
        if (!moved && Math.hypot(m.clientX - e.clientX, m.clientY - e.clientY) < slop) return;
        if (!moved && !c.isNew && !sel.includes(c.id!)) sel = [c.id!];
        moved = true;
        const d = clampMove(spans, channelAt(m) - i);
        if (d !== last) { last = d; put(d); }
      },
      end: (_, cancelled) => {
        if (cancelled) { if (last) put(0); }
        else if (!moved) mapClick(i);
      },
    });
  }

  // ── DMX curves (MA3 Patch > DMX Curves) ──
  // The pool and type assignments change at once (Oops undoes them); a
  // fixture's own curve is part of the fixture, so it is staged like the
  // rest of the patch.
  const curves = $derived(show?.dmx_curves ?? []);
  const curveById = (id: number) => curves.find((c) => c.id === id);
  /** The curve a new fixture's dimmer gets from its type. */
  const typeCurve = $derived(curveById(addModeDef?.dmx_curves?.Dimmer ?? -1)?.name ?? 'Linear');
  let curveSel = $state(2);
  let curveAttr = $state('Dimmer');
  const curve = $derived(curveById(curveSel) ?? curves[0]);
  const modeOf = (f: Fixture) => modesOf(f.fixture_type).find((m) => m.name === f.mode);
  const curveLabel = (f: Fixture, attr = 'Dimmer') => {
    const c = curveOf(f, modeOf(f), attr);
    if (!c) return '';
    const name = curveById(c.id)?.name ?? `#${c.id}`;
    return c.from === 'type' ? `${name} (type)` : name;
  };
  const selCurve = $derived(mixed(selected.map((f) => curveLabel(f, curveAttr) || 'Linear')));
  // Attributes the selection's modes have (a virtual dimmer counts).
  const selAttrs = $derived.by(() => {
    const out = new Set<string>();
    for (const f of selected) {
      const m = modeOf(f);
      if (m?.virtual_dimmer) out.add('Dimmer');
      for (const ch of m?.channels ?? []) out.add(ch.attribute);
    }
    return [...out];
  });
  $effect(() => { if (selAttrs.length && !selAttrs.includes(curveAttr)) curveAttr = selAttrs.includes('Dimmer') ? 'Dimmer' : selAttrs[0]; });
  const curveUsers = (id: number) => live.filter((f) => Object.values(f.dmx_curves ?? {}).includes(id)).length
    + types.reduce((n, t) => n + t.modes.filter((m) => Object.values(m.dmx_curves ?? {}).includes(id)).length, 0);
  const putCurve = (c: DmxCurve) => engine.send({ cmd: 'edit', op: 'put_dmx_curve', curve: c }).catch((e) => fail(e.message));
  function editCurve(patch: Partial<DmxCurve>) { if (curve) putCurve({ ...$state.snapshot(curve) as DmxCurve, ...patch }); }
  function setShape(kind: CurveShape['kind']) {
    if (!curve) return;
    const shape: CurveShape = kind === 'points'
      ? { kind, points: Array.from({ length: 5 }, (_, i) => [i / 4, applyCurve({ ...curve, min: 0, max: 1 }, i / 4)] as [number, number]) }
      : { kind } as CurveShape;
    editCurve({ shape });
  }
  function newCurve() {
    const id = Math.max(0, ...curves.map((c) => c.id)) + 1;
    putCurve({ id, name: `Curve ${id}`, shape: { kind: 'linear' }, min: 0, max: 1, zero_off: true });
    curveSel = id;
  }
  async function deleteCurve() {
    if (!curve) return;
    try { await engine.send({ cmd: 'edit', op: 'delete_dmx_curve', id: curve.id, force: true }); curveSel = curves[0]?.id ?? 1; }
    catch (e) { fail((e as Error).message); }
  }
  /** Per fixture: staged with the patch. `null` = back to the type's curve. */
  function assignFixtures(id: number | null) {
    if (!selected.length) return fail('Select fixtures first');
    touch();
    for (const f of selected) {
      const m = { ...(f.dmx_curves ?? {}) };
      if (id === null) delete m[curveAttr]; else m[curveAttr] = id;
      if (Object.keys(m).length) f.dmx_curves = m; else delete f.dmx_curves;
    }
  }
  /** For every fixture of the selection's type and mode: at once. */
  function assignType(id: number | null) {
    if (!selType || !selMode) return fail('Select fixtures of one type and mode');
    engine.send({ cmd: 'edit', op: 'set_dmx_curve', fixture_type: selType, mode: selMode, attribute: curveAttr, curve: id }).catch((e) => fail(e.message));
  }
  // ── Parameter list (MA3 Patch > Parameter List: Default, Default Preset) ──
  // A fixture's own defaults (Store Default, or typed here) are part of the
  // fixture, so changes here are staged with the rest of the patch.
  /** Attributes with an own default, over all units of the fixture. */
  const ownDefaults = (f: Fixture) => [...new Set(Object.values(f.defaults ?? {}).flatMap((d) => Object.keys(d)))];
  const selOwn = $derived([...new Set(selected.flatMap(ownDefaults))]);
  const sameKind = $derived(!!selType && !!selMode);
  type Param = { cell: number; attr: string; ch: NonNullable<ReturnType<typeof modeOf>>['channels'][number] };
  const params = $derived.by((): Param[] => {
    const m = one ? modeOf(one) : sameKind ? modeOf(selected[0]) : undefined;
    return (m?.channels ?? []).map((ch) => ({ cell: ch.cell ?? 0, attr: ch.attribute, ch }));
  });
  const ownOf = (f: Fixture, p: Param) => f.defaults?.[String(p.cell)]?.[p.attr];
  const linkOf = (f: Fixture, p: Param) => f.default_presets?.[String(p.cell)]?.[p.attr];
  const presetLabel = (id: number | undefined) => {
    if (id === undefined) return '';
    const pr = show?.presets.find((x) => x.id === id);
    if (!pr) return '';
    const a = presetAddress(pr);
    return pr.name && pr.name !== `Preset ${a}` ? `${a} ${pr.name}` : a;
  };
  /** One value for the whole selection, `undefined` = none of them, `null` = they differ. */
  const across = <T,>(xs: (T | undefined)[]) => (xs.every((x) => x === xs[0]) ? xs[0] : null);
  const pkey = (p: Param) => `${p.cell}:${p.attr}`;
  /** What you type: degrees for Pan/Tilt, else percent. */
  const toInput = (p: Param, v: number) => (p.ch.physical ? Math.round(p.ch.physical[0] + (p.ch.physical[1] - p.ch.physical[0]) * v) : Math.round(v * 1000) / 10);
  function startParam(p: Param, at: Element) {
    const v = across(selected.map((f) => ownOf(f, p)));
    const ph = p.ch.physical;
    calc.open({
      title: `${p.attr} default`, context: who, unit: ph ? '°' : '%', anchor: at.getBoundingClientRect(),
      value: toInput(p, typeof v === 'number' ? v : p.ch.default),
      min: ph ? Math.min(...ph) : 0, max: ph ? Math.max(...ph) : 100,
      apply: (n) => setOwn(p, Math.min(1, Math.max(0, ph ? (n - ph[0]) / (ph[1] - ph[0]) : n / 100))),
      specials: [{ label: 'Type default', run: () => setOwn(p, null) }],
    });
  }
  function setOwn(p: Param, v: number | null) {
    touch();
    const k = String(p.cell);
    for (const f of selected) {
      const d = { ...(f.defaults ?? {}) }, l = { ...(f.default_presets ?? {}) };
      const dc = { ...(d[k] ?? {}) }, lc = { ...(l[k] ?? {}) };
      if (v === null) delete dc[p.attr]; else dc[p.attr] = v;
      delete lc[p.attr];
      if (Object.keys(dc).length) d[k] = dc; else delete d[k];
      if (Object.keys(lc).length) l[k] = lc; else delete l[k];
      if (Object.keys(d).length) f.defaults = d; else delete f.defaults;
      if (Object.keys(l).length) f.default_presets = l; else delete f.default_presets;
    }
  }
  function resetAll() {
    if (!selected.length) return;
    touch();
    for (const f of selected) { delete f.defaults; delete f.default_presets; }
  }
  const dmxAt = (f: Fixture, p: Param) => (f.patch ? `${f.patch.universe}.${String(f.patch.address + p.ch.offset).padStart(3, '0')}` : '–');
  const unitName = (f: Fixture, p: Param) => (p.cell ? `${f.id}.${p.cell}` : String(f.id));
  const pct = (v: number) => Math.round(v * 100);
  const dmx = (v: number) => Math.round(v * 255);
  let probe = $state(0.1);
  const GW = 430, GH = 120;
</script>

<div class="patch">
  <section class="win work" aria-label="Patch editor" bind:this={workEl} data-advance={adding ? '' : undefined}>
    <div class="tabs">
      {#each TABS as t (t.id)}<button type="button" class="tab" class:on={panel === t.id} onclick={() => openPanel(t.id)}>{t.name}</button>{/each}
      <span class="who">{panel === 'fixture' ? '' : who}</span>
    </div>
    {#if panel === 'fixture'}
      {#if listing}
        {#if changing}<div class="cap"><button type="button" class="kind" onclick={() => (changing = false)}>Cancel</button><span class="t">Type for {who}</span></div>{/if}
        <FixtureLibrary {types} bind:query={typeQuery} picked={(changing ? selType : null) ?? ''} info={typeInfo} onremove={removeType} onpick={pickType}
          patched={(id) => pd.draft.filter((f) => f.fixture_type === id).length} />
      {:else}
          <div class="body" use:scrollbar>
            {#if adding}
              <div class="cap">New {typeName(typeSel)}</div>
              <div class="props">
                <label class="prow"><span class="n">Name</span><input bind:value={addName} oninput={() => (nameTouched = true)} onkeydown={(e) => { if (e.key === 'Enter') advance(e.currentTarget); }} spellcheck="false" /></label>
                <label class="prow"><span class="n">Mode</span>
                  <Select label="Mode" bind:value={addMode} options={modesOf(typeSel).map((m) => ({ value: m.name, label: `${m.name} · ${m.footprint} ch` }))} /></label>
                <label class="prow"><span class="n">Count</span><input class="m" type="number" min="1" max="512" bind:value={addCount} /></label>
                <label class="prow"><span class="n">First FID</span><input class="m" type="number" min="1" bind:value={addId} oninput={() => (idTouched = true)} /></label>
                <label class="prow"><span class="n">Patch at</span><input class="m" inputmode="decimal" data-calc-kind="address" bind:value={addAddr} oninput={() => (addrTouched = true)} placeholder="unpatched" spellcheck="false" /></label>
                {@render flips((k) => canFlip(addModeDef, k), (k) => !!addFlips[k], (k) => { if (addFlips[k]) delete addFlips[k]; else addFlips[k] = true; })}
                {#if addDims}
                  <label class="prow"><span class="n">Dimmer curve</span>
                    <Select label="Dimmer curve" bind:value={addCurve} options={[{ value: '', label: `${typeCurve} (type)` }, ...curves.map((c) => ({ value: String(c.id), label: c.name }))]} /></label>
                {/if}
              </div>
            {:else}
              <div class="cap">{who}</div>
              <div class="props">
                {@render field('name', 'Name', one ? one.name : `${selected[0].name.replace(/\s*\d+$/, '')} 1…${selected.length}`)}
                {@render field('fid', 'FID', range(selected.map((f) => f.id)))}
                {@render field('patch', 'Patch', patchText)}
                <button type="button" class="prow" onclick={changeType}><span class="n">Type</span><span class="l">{selType ? typeName(selType) : 'mixed'}</span><span class="go">›</span></button>
                {#if editing === 'mode' && selType}
                  <label class="prow on"><span class="n">Mode</span>
                    <Select label="Mode" autoOpen value={selMode ?? undefined} placeholder="mixed" onchange={(v) => setMode(v)} onclose={() => (editing = null)}
                      options={modesOf(selType).map((m) => ({ value: m.name, label: `${m.name} · ${m.footprint} ch` }))} /></label>
                {:else}
                  <button type="button" class="prow" disabled={!selType || (!!selMode && modesOf(selType).length === 1)} onclick={() => (editing = 'mode')}><span class="n">Mode</span><span class="l">{selMode ? `${selMode} · ${footprint(types, selected[0])} ch` : 'mixed'}</span></button>
                {/if}
                <div class="prow ro"><span class="n">Groups</span><span class="l">{one ? groupsOf(one.id) || '–' : '…'}</span></div>
                {@render flips((k) => (k === 'reverse_cells' ? selected.every((f) => canFlip(modeOf(f), k)) : selected.some((f) => canFlip(modeOf(f), k))), inv, toggleInvert)}
                <button type="button" class="prow" onclick={() => { curveAttr = 'Dimmer'; const c = one ? curveOf(one, modeOf(one), 'Dimmer') : null; if (c) curveSel = c.id; panel = 'curves'; }}>
                  <span class="n">Dimmer curve</span><span class="l">{selCurve ?? 'mixed'}</span></button>
                <button type="button" class="prow" class:sel={selOwn.length > 0} onclick={() => { panel = 'params'; editing = null; }}>
                  <span class="n">Parameter list</span><span class="l">{selOwn.length ? `Own default: ${selOwn.join(', ')}` : 'Type defaults'}</span></button>
                {#if one && cellsOf(one)}
                  <div class="prow ro"><span class="n">Cells</span><span class="l">{cellsOf(one)} · {one.id}.1 thru {one.id}.{cellsOf(one)}</span></div>
                {/if}
                {#each [['position', 'Pos m'], ['rotation', 'Rot °']] as [row, label] (row)}
                  <div class="prow xyz"><span class="n">{label}</span>{#each ['X', 'Y', 'Z'] as k, i (k)}<button type="button" class="v" data-field="{row}.{i}" aria-label="{label} {k}" onclick={() => startEdit(`${row}.${i}`)}><i>{k}</i>{placeOf(row as 'position' | 'rotation', i)}</button>{/each}</div>
                {/each}
              </div>
            {/if}
          </div>
          <div class="fn one" class:two={adding}>
            {#if adding}<button type="button" class="tile c" onclick={() => { addCount = 1; startNew(); }}>Cancel</button>
            <button type="button" class="tile c sel" data-advance-end disabled={!typeSel || !addMode} onclick={add}
              onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); e.stopPropagation(); add(); } /* else the command line takes it */ }}>Add {Math.max(1, addCount || 1)} fixture{addCount > 1 ? 's' : ''}</button>
            {:else}<button type="button" class="tile c" onclick={startNew}>New fixtures…</button>{/if}
          </div>
      {/if}
    {:else if panel === 'curves'}
      <div class="wb" use:scrollbar>
        <div class="cpool">
          {#each curves as c (c.id)}
            <button type="button" class="tile cv" class:sel={c.id === curve?.id} class:bad={!isMonotonic(c)} onclick={() => (curveSel = c.id)}>
              <svg viewBox="0 0 60 26" preserveAspectRatio="none"><path d={curvePath(c, 60, 26, 30)} /></svg>
              <span class="l">{c.name}</span><span class="n">{c.id}{curveUsers(c.id) ? ` · ${curveUsers(c.id)}×` : ''}</span>
            </button>
          {/each}
          <button type="button" class="tile cv c" onclick={newCurve}>+ New</button>
        </div>
        {#if curve}
          <div class="graph">
            <svg viewBox="-28 -6 {GW + 44} {GH + 24}" role="img" aria-label="Curve {curve.name}">
              {#each [0, 0.25, 0.5, 0.75, 1] as t}
                <line class="gl" x1={t * GW} y1="0" x2={t * GW} y2={GH} /><line class="gl" x1="0" y1={GH - t * GH} x2={GW} y2={GH - t * GH} />
                <text class="ax" x={t * GW} y={GH + 14} text-anchor="middle">{pct(t)}%</text>
                <text class="ax" x="-4" y={GH - t * GH + 3} text-anchor="end">{dmx(t)}</text>
              {/each}
              <path class="lin" d="M0,{GH}L{GW},0" />
              <path class="cur" d={curvePath(curve, GW, GH)} />
              <line class="pr" x1={probe * GW} y1={GH} x2={probe * GW} y2={GH - applyCurve(curve, probe) * GH} />
              <circle class="pr" cx={probe * GW} cy={GH - applyCurve(curve, probe) * GH} r="3.5" />
              {#if curve.shape.kind === 'points'}{#each curve.shape.points as [x, y]}<rect class="pt" x={x * GW - 4} y={GH - (curve.min + (curve.max - curve.min) * y) * GH - 4} width="8" height="8" />{/each}{/if}
            </svg>
            <label class="probe"><span>Fader {pct(probe)} % → DMX {dmx(applyCurve(curve, probe))}{curve.shape.kind === 'linear' && !curve.min && curve.max === 1 ? '' : ` (linear ${dmx(probe)})`}</span>
              <input type="range" min="0" max="1" step="0.01" bind:value={probe} /></label>
          </div>
          <div class="tiles">
            <label class="tile ed"><span class="n">NAME</span><input value={curve.name} onchange={(e) => editCurve({ name: e.currentTarget.value })} spellcheck="false" /></label>
            <label class="tile ed"><span class="n">SHAPE</span>
              <Select label="Shape" value={curve.shape.kind} onchange={(v) => setShape(v as CurveShape['kind'])} options={SHAPES.map((x) => ({ value: x.kind, label: x.label }))} /></label>
            <button type="button" class="tile" class:sel={curve.zero_off} onclick={() => editCurve({ zero_off: !curve.zero_off })}><span class="n">0 STAYS DARK</span><span class="l">{curve.zero_off ? 'Yes' : 'No'}</span></button>
            <label class="tile ed"><span class="n">MIN · DMX</span><input class="m" type="number" min="0" max="255" value={dmx(curve.min)} onchange={(e) => editCurve({ min: +e.currentTarget.value / 255 })} /></label>
            <label class="tile ed"><span class="n">MAX · DMX</span><input class="m" type="number" min="0" max="255" value={dmx(curve.max)} onchange={(e) => editCurve({ max: +e.currentTarget.value / 255 })} /></label>
            <button type="button" class="tile c" onclick={deleteCurve}>Delete curve</button>
          </div>
          {#if selected.length}
            <div class="assign">
              <span class="h">Use <b>{curve.name}</b> for</span>
              <Select class="attr" label="Attribute" bind:value={curveAttr} options={selAttrs.map((a) => ({ value: a, label: a }))} />
              <span class="h">now: {selCurve ?? 'mixed'}</span>
            </div>
            <div class="acts">
              <button type="button" class="tile c" onclick={() => assignFixtures(curve.id)}>{one ? `Fixture ${one.id}` : `${selected.length} fixtures`}<small>staged, Apply</small></button>
              <button type="button" class="tile c" disabled={!selType || !selMode} onclick={() => assignType(curve.id)}>All {selType ? typeOf(selType)?.name : 'mixed'} · {selMode ?? 'mixed'}<small>fixture type, at once</small></button>
              <button type="button" class="tile c" onclick={() => { assignFixtures(null); assignType(null); }}>Linear<small>clear both</small></button>
            </div>
          {:else}
            <div class="help">Select fixtures in the table to give them this curve, one by one or for their whole fixture type.</div>
          {/if}
        {/if}
      </div>
    {:else if panel === 'params'}
      <div class="wb" use:scrollbar>
        {#if !selected.length}
          <div class="help">Select fixtures in the table to see their parameters and defaults.</div>
        {:else if !params.length}
          <div class="help">Select fixtures of one type and mode to see their parameters together.</div>
        {:else}
          <div class="plist" use:scrollbar>
            <table>
              <thead><tr><th>Unit</th><th>Attribute</th><th>DMX</th><th>Type</th><th>Default</th><th>Default preset</th><th></th></tr></thead>
              <tbody>
                {#each params as p (pkey(p))}
                  {@const own = across(selected.map((f) => ownOf(f, p)))}
                  {@const link = across(selected.map((f) => linkOf(f, p)))}
                  <tr class:own={own !== undefined}>
                    <td class="m">{one ? unitName(one, p) : p.cell ? `.${p.cell}` : ''}</td>
                    <td>{p.attr}</td>
                    <td class="m dim">{one ? dmxAt(one, p) : `+${p.ch.offset + 1}`}</td>
                    <td class="m dim">{valueText(p.ch, p.ch.default)}</td>
                    <td class="m dv" onclick={(e) => startParam(p, e.currentTarget)}>{own === null ? 'mixed' : own === undefined ? '' : valueText(p.ch, own)}</td>
                    <td class:dim={link === null}>{link === null ? 'mixed' : presetLabel(link)}</td>
                    <td class="rs">{#if own !== undefined}<button type="button" class="kind" onclick={() => setOwn(p, null)} aria-label="Back to the type's default">Reset</button>{/if}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
          <div class="acts">
            <button type="button" class="tile c" disabled={!selected.some((f) => ownDefaults(f).length)} onclick={resetAll}>Reset all to type defaults<small>staged, Apply</small></button>
          </div>
          <div class="help">Tap a Default to type one ({'%'}, degrees for Pan and Tilt). <b>Store Default</b> on the command line stores the programmer's values here; <b>At Default</b> calls them. Empty = the fixture type's default.</div>
        {/if}
      </div>
    {/if}
  </section>

  <section class="win" aria-label="Patch" style="flex:2 1 0;min-width:0">
    <div class="pt">
      <!-- One row, level with the editor's tabs: the tabs, then what belongs to the open one (Moriz, 31 Dec). -->
      <div class="tabs">
        <button type="button" class="tab" class:on={shown === 'list'} onclick={() => showTab('list')}>List</button>
        <button type="button" class="tab" class:on={shown === 'diagram'} onclick={() => showTab('diagram')}>Diagram</button>
        {#if shown === 'list'}<span class="who">{pd.draft.length} fixtures · {universesUsed.size} universe{universesUsed.size === 1 ? '' : 's'}{dirty ? ` · ${nChanges} change${nChanges > 1 ? 's' : ''} staged` : ''}</span>
        {:else}{@render universeBar()}{/if}
      </div>
      {#if shown === 'diagram'}{@render universeMap()}{:else}
      <div class="scroll" use:scrollbar bind:this={listEl}>
        <table>
          <thead><tr><th>FID</th><th>Name</th><th>Type</th><th>Mode</th><th>Patch</th><th>Ch</th><th>Dimmer curve</th><th>Own defaults</th><th>Groups</th><th>Pos X / Y / Z</th><th>Rot X / Y / Z</th><th></th></tr></thead>
          <tbody use:listSelect={rowSel}>
            {#each sorted as f (f)}
              {@const st = rowState(f)}
              {@const bad = problems.get(f.id)}
              {@const nc = cellsOf(f)}
              <tr class:hov={hoverId === f.id} class:lrn={sel.includes(f.id)} class:bad={!!bad} data-sel={String(f.id)}>
                <td class="m">{f.id}</td><td class="nm">{#if nc}<button type="button" class="fold" class:open={unfolded.has(f.id)} onclick={() => flipCells(f.id)} aria-expanded={unfolded.has(f.id)} aria-label="{unfolded.has(f.id) ? 'Fold' : 'Unfold'} {nc} cells of {f.name}"></button>{/if}{f.name}{#if nc && !unfolded.has(f.id)}<span class="kids">{nc}</span>{/if}</td><td>{typeName(f.fixture_type)}</td><td>{f.mode}</td>
                <td class="m">{fmtAddress(f.patch)}</td><td class="m">{footprint(types, f)}</td><td class:dim={curveLabel(f).endsWith('(type)')}>{curveLabel(f)}</td><td class="od">{ownDefaults(f).join(', ')}</td><td>{groupsOf(f.id)}</td><td class="m">{placeText(f.position)}</td><td class="m">{f.position ? placeText(f.rotation ?? [0, 0, 0]) : ''}</td>
                <td class="st">{#if bad}<span class="err">{bad}</span>{:else if st}<span class="yl">{st}</span>{/if}</td>
              </tr>
              {#if unfolded.has(f.id)}
                {#each cellRows(f) as c (c.id)}
                  <tr class="sub"><td class="m">{c.id}</td><td class="nm">{c.name}</td><td></td><td></td><td class="m">{fmtAddress(c.addr)}</td><td class="m">{c.ch}</td><td></td><td></td><td></td><td></td><td></td><td></td></tr>
                {/each}
              {/if}
            {/each}
            {#each deleted as f (f.id)}
              <tr class="gone"><td class="m">{f.id}</td><td>{f.name}</td><td>{typeName(f.fixture_type)}</td><td>{f.mode}</td><td class="m">{fmtAddress(f.patch)}</td><td></td><td></td><td></td><td></td><td></td><td></td><td class="st err">deleted</td></tr>
            {/each}
            {#if !pd.draft.length && !deleted.length}<tr><td colspan="12" class="dim">No fixtures yet. Pick a type on the left.</td></tr>{/if}
          </tbody>
        </table>
      </div>
      {/if}
      {#if note}<div class="note {note.error ? 'err' : 'pb'}">{note.text}</div>{/if}
      <div class="fn">
        <button type="button" class="tile c" onclick={repatch}>Repatch</button>
        <button type="button" class="tile c" onclick={unpatch}>Unpatch</button>
        <button type="button" class="tile c" onclick={changeType}>Change type</button>
        <button type="button" class="tile c" onclick={remove}>Delete</button>
        <button type="button" class="tile c" disabled={!pd.edited} onclick={discard}>Discard</button>
        <button type="button" class="tile c" class:sel={dirty} class:bad={dirty && problems.size > 0} disabled={!dirty} onclick={apply}>Apply{dirty ? ` (${nChanges})` : ''}</button>
      </div>
    </div>
  </section>
</div>

{#snippet universeBar()}
    <div class="uh"><b>Universe {universe}</b><span class="ui">{mapInfo || `${used} of 512`}</span>
      <div class="legend">
        {#if COLS === 32}<span><i style="background:var(--sel)"></i>{adding ? 'new' : 'selected'}</span>{/if}
        {#if hasStaged}<span><i style="background:{STAGED}"></i>staged</span>{/if}
        {#if hasOverlap}<span><i style="background:var(--warn)"></i>overlap</span>{/if}
      </div>
      <button type="button" class="kind" disabled={universe <= 1} onclick={() => universe--} aria-label="Previous universe"><Icon n="left" /></button>
      <button type="button" class="kind" disabled={universe > lastU} onclick={() => universe++} aria-label="Next universe"><Icon n="right" /></button>
      {#if COLS === 32}<span>{artnetLabel}</span>{/if}</div>
{/snippet}

{#snippet universeMap()}
  <div class="uni">
    <div class="mscroll" use:scrollbar bind:clientWidth={mapW} bind:clientHeight={mapH}>
      <!-- A press on a used channel is a drag or a tap (mapDown); click is left for free channels and the keyboard. -->
      <div class="rows" style="--rh:{rowH}px" aria-hidden="true">{#each { length: ROWS } as _, r}<span>{r * COLS + 1}</span>{/each}</div>
      <div class="map" class:low={rowH < 32} style="--rh:{rowH}px;--cols:{COLS}" role="group" aria-label="Universe {universe} channels" bind:this={mapEl} onpointerleave={() => (hoverId = null)}>{#each cells as c, i}<button type="button" class:grab={c.isNew || c.id !== null} class:join={c.join} class:hov={hoverId !== null && c.id === hoverId} style="background:{c.color};--c:{c.color}" aria-label={c.title || `Channel ${i + 1}`}
        onpointerenter={(e) => mapHover(e, i)} onpointerdown={(e) => mapDown(e, i)} onclick={(e) => { if (e.detail === 0 || (!c.isNew && c.id === null)) mapClick(i); }}>{#if c.label}{@const n = runFrom(i)}<span style="width:calc({n * 100}% + {n - 1}px - 4px)"><b>{c.label}</b>{n > 2 ? ` ${nameOf(c)}` : ''}</span>{/if}{#if c.attr}<i>{c.attr}</i>{/if}</button>{/each}</div>
    </div>
  </div>
{/snippet}

<!-- Yes / no settings: one row of keys, lit = on, a lit frame only = the selection differs (Moriz, 27 Dec). -->
{#snippet flips(can: (k: Flip) => boolean, on: (k: Flip) => boolean | null, flip: (k: Flip) => void)}
  {#each [['Invert', [['invert_pan', 'Pan'], ['invert_tilt', 'Tilt']]], ['Reverse', [['reverse_cells', 'Cells']]]] as [string, [Flip, string][]][] as [label, keys] (label)}
    {@const shown = keys.filter(([k]) => can(k))}
    {#if shown.length}
      <div class="prow"><span class="n">{label}</span>
        <div class="keys">{#each shown as [k, name] (k)}{@const v = on(k)}
          <button type="button" class="tile c" class:sel={v === true} class:mix={v === null} aria-pressed={v === null ? 'mixed' : v} aria-label="{label} {name}" onclick={() => flip(k)}>{name}{v === null ? ' · mixed' : ''}</button>{/each}</div>
      </div>
    {/if}
  {/each}
{/snippet}

{#snippet field(key: string, label: string, value: string)}
  {#if editing === key}
    <label class="prow on"><span class="n">{label}</span>
      <input bind:value={text} use:autofocus onkeydown={keyDown} onblur={() => { if (editing !== key) return; if (text === textWas) editing = null; else setName(); }} spellcheck="false" /></label>
  {:else}
    <button type="button" class="prow" data-field={key} onclick={() => startEdit(key)}><span class="n">{label}</span><span class="l">{value}</span></button>
  {/if}
{/snippet}

<style>
  .patch { flex: 1; min-height: 0; display: flex; gap: 2px; }
  .work > :global(.lib) { flex: 1; }
  .work { flex: 1 1 0; min-width: 330px; container-type: inline-size; }
  .tabs { display: flex; align-items: center; flex: none; padding: 0 6px; background: #1a1a1a; border-bottom: 1px solid var(--line); overflow: hidden; }
  .tab { height: 38px; flex: none; background: transparent; border: 0; border-bottom: 2px solid transparent; color: #a8a8a8; padding: 0 14px; white-space: nowrap; }
  .tab.on { color: var(--sel); border-bottom-color: var(--sel); }
  .who { margin-left: auto; padding: 0 6px; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 12px; color: #a8a8a8; }
  .cap { flex: none; display: flex; align-items: center; min-height: 44px; padding: 4px 8px; font-size: 13px; font-weight: 700; color: var(--bright); }
  .body { flex: 1; min-height: 0; overflow-y: auto; }
  .uni { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  .tabs .uh { flex: 1; min-width: 0; padding: 0 2px 0 16px; } .tabs .uh .kind { width: 44px; height: 34px; flex: none; }
  .mscroll { flex: 1; min-height: 0; overflow: auto; display: flex; }
  /* Details as a list: name left, value right, the whole row is the target. */
  .prow { display: flex; align-items: center; gap: 8px; width: 100%; min-height: 44px; box-sizing: border-box; padding: 0 8px; border: 0; border-top: 1px solid #1f1f1f; background: none; font: inherit; font-size: 13px; text-align: left; color: var(--bright); }
  .prow .n { flex: none; width: 104px; color: #8a8a8a; font: inherit; font-size: 12px; text-transform: none; letter-spacing: 0; }
  .prow .l { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 13px; }
  .cap .kind { height: 36px; padding: 0 12px; font-size: 12px; }
  .cap .t { margin-left: 8px; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .keys { flex: 1; min-width: 0; display: flex; gap: 2px; margin-left: -7px; }
  .keys .tile { flex: 1; height: 38px; min-width: 0; padding: 0 6px; font-size: 13px; }
  .keys .tile:not(.sel) { color: #a8a8a8; }
  .keys .tile.mix { border-color: var(--sel-edge); color: var(--sel); }
  .xyz { gap: 2px; }
  .xyz .n { width: 110px; }
  .xyz .v { flex: 1 1 0; min-width: 0; height: 36px; padding: 0 5px; text-align: left; background: #0d0d0d; border: 1px solid var(--tile-line); border-radius: 2px; color: var(--bright); font-size: 12px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .xyz .v i { font-style: normal; color: #8a8a8a; margin-right: 5px; }
  .prow .go { color: #8a8a8a; }
  .prow.sel .l { color: var(--sel); }
  .prow.ro .l { color: #a8a8a8; }
  button.prow:hover:not(:disabled) { background: #181818; }
  .prow input, .prow :global(.sdd) { flex: 1; min-width: 0; height: 38px; box-sizing: border-box; margin-left: -7px; padding: 0 6px; background: #0d0d0d; border: 1px solid var(--tile-line); border-radius: 2px; color: var(--bright); font-size: 13px; }
  .prow input:not(.m) { font-family: inherit; }
  .prow input:focus { border-color: var(--sel-edge); outline: none; }
  .uh { display: flex; align-items: center; gap: 8px; padding: 6px 8px 0; font-size: 12px; color: #a8a8a8; }
  .uh { white-space: nowrap; }
  .uh b { color: var(--bright); }
  .uh .ui { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .pt { height: 100%; display: flex; flex-direction: column; }
  .scroll { flex: 1; min-height: 0; overflow: auto; }
  tr { cursor: pointer; }
  /* Rows a finger can hit (Moriz, 27 Dec). */
  .scroll tbody td, .plist tbody td { height: 38px; }
  tr.hov td { background: #2e2e2e; color: var(--bright); }
  tr.lrn td { background: var(--sel-bg); color: var(--sel); }
  tr.bad td { background: #2a1616; }
  tr.gone td { color: #6d4b4b; text-decoration: line-through; cursor: default; }
  tr.gone td.st { text-decoration: none; }
  .st { font-size: 11px; }
  .fn { display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: 2px; padding: 3px; flex: none; }
  .fn.one { grid-template-columns: minmax(0, 1fr); border-top: 1px solid var(--line); }
  .fn.one.two { grid-template-columns: minmax(0, 1fr) minmax(0, 2fr); }
  .fn .tile { padding: 0 2px; }
  .fn .tile { height: 46px; }
  .tile:disabled { opacity: .4; }
  .tile.bad { border-color: var(--warn); color: var(--warn); background: #2a1616; }
  .note { padding: 4px 8px; font-size: 11px; flex: none; }
  .rows, .map { display: grid; grid-auto-rows: var(--rh); row-gap: 3px; padding: 6px 0; align-content: start; }
  .rows { flex: none; width: 34px; }
  .rows span { display: flex; align-items: center; justify-content: flex-end; padding-right: 6px; font-size: 11px; color: #8a8a8a; font-variant-numeric: tabular-nums; }
  .map { flex: 1; min-width: 0; grid-template-columns: repeat(var(--cols), minmax(0, 1fr)); column-gap: 1px; padding-right: 8px; }
  .map button { min-width: 0; min-height: 0; border: 0; padding: 0; border-radius: 0; }
  /* Cells you can drag keep the finger; free ones still scroll the page. */
  .map .grab { touch-action: none; cursor: grab; }
  .map .hov { filter: brightness(1.18); }
  .map button { position: relative; overflow: visible; }
  .map button:has(span) { z-index: 1; } /* the number may run over its next channels */
  .map .join { box-shadow: 1px 0 0 var(--c); }
  .map span { position: absolute; z-index: 1; left: 4px; top: 3px; font-size: 12px; line-height: 16px; text-align: left; color: #000c; white-space: nowrap; overflow: hidden; pointer-events: none; }
  .map i { position: absolute; left: 0; right: 0; bottom: 3px; padding: 0 1px; font-style: normal; font-size: 10px; line-height: 12px; text-align: center; color: #0009; overflow: hidden; pointer-events: none; }
  .map.low i { display: none; }
  .map.low span { top: 50%; transform: translateY(-50%); }
  .legend { flex: 0 1 auto; min-width: 0; overflow: hidden; display: flex; gap: 12px; font-size: 11px; color: #a8a8a8; }
  .legend span { display: flex; align-items: center; gap: 5px; }
  .legend i { width: 10px; height: 10px; display: inline-block; }
  .kind { height: var(--chip-h); min-width: var(--chip-h); padding: 0 8px; border: 1px solid var(--tile-line); background: var(--tile); border-radius: 2px; font-size: 11px; color: #a8a8a8; }
  .kind:disabled { opacity: .35; }
  .tiles { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 2px; padding: 3px; }
  .tiles .tile { height: 50px; }
  .tile.ed { cursor: text; }
  .tile.ed input { width: 100%; min-width: 0; height: 24px; background: #0d0d0d; border: 1px solid var(--tile-line); color: var(--bright); border-radius: 2px; padding: 0 4px; font-size: 12px; box-sizing: border-box; }
  .tile.ed input:focus { border-color: var(--sel-edge); outline: none; }
  .acts { display: flex; gap: 2px; padding: 0 3px 3px; }
  .acts .tile { height: 46px; flex: 1; }
  .cpool { display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: 2px; padding: 3px; }
  .cpool .cv { height: 58px; display: flex; flex-direction: column; align-items: stretch; justify-content: flex-end; gap: 1px; padding: 4px 5px; min-width: 0; }
  .cv .l, .cv .n { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; text-align: left; }
  .cv .l { font-size: 11px; }
  .cv svg { width: 100%; height: 20px; flex: 1; min-height: 0; }
  .cv svg path { fill: none; stroke: #8fa8c8; stroke-width: 1.5; vector-effect: non-scaling-stroke; }
  .cv.sel svg path { stroke: var(--sel); }
  .cv.bad .l { color: var(--warn); }
  .graph { padding: 4px 6px 0; }
  .graph svg { width: 100%; display: block; }
  .graph .gl { stroke: #262626; stroke-width: 1; }
  .graph .ax { fill: #6d6d6d; font-size: 9px; }
  .graph .lin { stroke: #3a3a3a; stroke-dasharray: 3 3; fill: none; }
  .graph .cur { stroke: var(--sel); stroke-width: 2; fill: none; }
  .graph .pr { stroke: #a8a8a8; fill: #a8a8a8; }
  .graph .pt { fill: #0d0d0d; stroke: var(--sel); }
  .probe { display: flex; align-items: center; gap: 8px; font-size: 11px; color: #a8a8a8; padding: 2px 4px 4px; }
  .probe span { flex: none; min-width: 190px; font-variant-numeric: tabular-nums; }
  .probe input { flex: 1; }
  .assign { display: flex; align-items: center; gap: 8px; padding: 6px 8px 4px; font-size: 12px; color: #a8a8a8; }
  .assign b { color: var(--bright); }
  .acts .tile small { display: block; font-size: 10px; color: #8a8a8a; font-weight: 400; }
  td.dim { color: #7a7a7a; }
  td.od { color: var(--bright); max-width: 140px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .plist { flex: 1; min-height: 0; overflow: auto; }
  .plist tr { cursor: default; }
  .plist tr.own td { color: var(--bright); }
  .plist tr.own td.dv { color: var(--sel); }
  .plist td.dv { cursor: pointer; min-width: 56px; }
  .plist td.rs { width: 1%; padding-top: 0; padding-bottom: 0; }
  .plist td.rs .kind { height: 22px; }
  .plist td { height: 26px; }
  /* Sub-fixture fold (same look as the Fixture sheet). */
  td.nm { position: relative; padding-left: 28px; }
  tr.sub td { color: #8a8a8a; cursor: default; }
  tr.sub td:first-child { padding-left: 16px; }
  tr.sub td.nm { padding-left: 40px; }
  .fold { position: absolute; left: -8px; top: 0; bottom: 0; width: 36px; min-height: 0; padding: 0; border: 0; background: none; color: #8a8a8a; cursor: pointer; }
  .fold::before { content: ''; position: absolute; left: 17px; top: 50%; margin-top: -5px; border-left: 7px solid currentColor; border-top: 5px solid transparent; border-bottom: 5px solid transparent; transition: transform .12s; }
  .fold.open::before { transform: rotate(90deg); }
  .fold:hover { color: #d0d0d0; }
  .kids { margin-left: 6px; font-size: 11px; color: #6a6a6a; }
  .help { padding: 6px 10px; font-size: 11px; line-height: 1.5; color: #a8a8a8; }
  .probe input { min-width: 0; }
  @container (max-width: 420px) {
    .tab { padding: 0 8px; font-size: 12px; }
    .who { display: none; }
    .acts { flex-direction: column; }
    .acts .tile { flex: none; }
  }
</style>
