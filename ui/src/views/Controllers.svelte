<script lang="ts">
  // Menu > Controllers (canvas "Pult · Channel strips", #setup): draw the
  // controller (or start from a built-in one), learn its controls, cut it
  // into sections (strips found from the columns, knob bank, pads,
  // extras) and say what each row plays. Saved in the show (set_ui
  // `controllers`); every change writes the device's bindings for it
  // (input_surface), and the Playbacks window draws its strips.
  import { onDestroy, untrack } from 'svelte';
  import Window from '../components/Window.svelte';
  import Select from '../components/Select.svelte';
  import { engine } from '../lib/engine.svelte';
  import { gridWidth } from '../lib/ring.svelte';
  import { MODES } from '../lib/input';
  import { COMMAND_KEYS, CONTROLLER_KEYS } from '../lib/commandKeys';
  const KEY_LABELS = [...new Set([...COMMAND_KEYS, ...CONTROLLER_KEYS].map((k) => k.l))];
  import {
    bindingsFor, PALETTE, controlKey, controlLabel, ctlName, extraPlays, findSections, fromTemplate, newId, readControllers, stripRows, stripsOf, TEMPLATES,
    type Controller, type Ctl, type CtlKind, type ExtraPlay, type RowPlay, type Section, type SectionKind,
  } from '../lib/controllers';
  import type { InputControl, InputMode } from '../lib/types';

  const show = $derived(engine.show);
  const inp = $derived(engine.snap?.input);
  const list = $derived(readControllers(show));
  let selId = $state<string | null>(null);
  const c = $derived(list.find((x) => x.id === selId) ?? list[0] ?? null);
  let err = $state('');
  let picking = $state(false);

  async function saveList(next: Controller[]) {
    try { await engine.send({ cmd: 'set_ui', key: 'controllers', value: next.length ? next : null }); err = ''; }
    catch (e) { err = (e as Error).message; }
  }
  /** Writes the controller's bindings (replaces the ones it made before). */
  async function apply(k: Controller, empty = false) {
    try { await engine.send({ cmd: 'input_surface', surface: k.id, bindings: empty ? [] : bindingsFor(k, gridWidth(show?.input)) }); }
    catch (e) { err = (e as Error).message; }
  }
  async function update(fn: (k: Controller) => Controller) {
    if (!c) return;
    const next = fn(structuredClone($state.snapshot(c)) as Controller);
    await saveList(list.map((x) => (x.id === next.id ? next : x)));
    await apply(next);
  }
  async function add(t: (typeof TEMPLATES)[number]) {
    const k = fromTemplate(t, (inp?.devices ?? []).map((d) => d.name));
    await saveList([...list, k]);
    await apply(k);
    selId = k.id; picking = false; sel = [];
  }
  let delArmed = $state(false);
  async function remove() {
    if (!c) return;
    if (!delArmed) { delArmed = true; setTimeout(() => (delArmed = false), 3000); return; }
    delArmed = false;
    const k = c;
    await apply(k, true);
    await saveList(list.filter((x) => x.id !== k.id));
    selId = null; sel = [];
  }

  // Opening the page writes every controller's bindings again, so older
  // ones pick up what newer Pult versions add (e.g. section colours).
  let reapplied = false;
  $effect(() => { if (!reapplied && show) { reapplied = true; untrack(() => list.forEach((k) => apply(k))); } });

  // ---- drawing -----------------------------------------------------------
  const CELL = 54;
  const KINDS: { id: CtlKind; label: string }[] = [
    { id: 'knob', label: 'Knob' }, { id: 'encoder', label: 'Encoder' }, { id: 'fader', label: 'Fader' }, { id: 'key', label: 'Key' }, { id: 'pad', label: 'Pad' },
  ];
  let tool = $state<'select' | CtlKind>('select');
  let sel = $state<string[]>([]);
  const cols = $derived(Math.max(12, ...(c?.ctls ?? []).map((k) => k.x + 2)));
  const rows = $derived(Math.max(6, ...(c?.ctls ?? []).map((k) => k.y + 2)));
  const secOf = (id: string) => c?.sections.findIndex((s) => s.ctls.includes(id)) ?? -1;
  const colorOf = (id: string) => { const i = secOf(id); return i < 0 ? '' : PALETTE[i % PALETTE.length]; };
  const label = (k: Ctl) => k.name || (c ? ctlName(c, k) : '');

  let board = $state<HTMLDivElement>();
  let lasso = $state<{ x0: number; y0: number; x1: number; y1: number } | null>(null);
  let moving = $state<{ id: string; dx: number; dy: number } | null>(null);
  const cellAt = (ev: PointerEvent) => {
    const r = board!.getBoundingClientRect();
    return { x: Math.floor((ev.clientX - r.left) / CELL), y: Math.floor((ev.clientY - r.top) / CELL), px: ev.clientX - r.left, py: ev.clientY - r.top };
  };
  function boardDown(ev: PointerEvent) {
    if (!c || ev.button !== 0) return;
    const at = cellAt(ev);
    const hit = c.ctls.find((k) => k.x === at.x && k.y === at.y);
    if (tool !== 'select') {
      if (hit) return;
      const id = newId('c');
      update((k) => ({ ...k, ctls: [...k.ctls, { id, kind: tool as CtlKind, x: at.x, y: at.y }] }));
      sel = [id];
      return;
    }
    (ev.currentTarget as HTMLElement).setPointerCapture(ev.pointerId);
    if (hit) {
      if (ev.shiftKey || ev.metaKey || ev.ctrlKey) { sel = sel.includes(hit.id) ? sel.filter((x) => x !== hit.id) : [...sel, hit.id]; return; }
      if (!sel.includes(hit.id)) sel = [hit.id];
      moving = { id: hit.id, dx: 0, dy: 0 };
      start = at;
    } else {
      if (!(ev.shiftKey || ev.metaKey || ev.ctrlKey)) sel = [];
      lasso = { x0: at.px, y0: at.py, x1: at.px, y1: at.py };
    }
  }
  let start = { x: 0, y: 0 };
  function boardMove(ev: PointerEvent) {
    if (!board) return;
    const at = cellAt(ev);
    if (moving) moving = { ...moving, dx: at.x - start.x, dy: at.y - start.y };
    else if (lasso) lasso = { ...lasso, x1: at.px, y1: at.py };
  }
  function boardUp() {
    if (moving && c && (moving.dx || moving.dy)) {
      const { dx, dy } = moving;
      const ids = new Set(sel);
      const moved = c.ctls.map((k) => (ids.has(k.id) ? { ...k, x: k.x + dx, y: k.y + dy } : k));
      const clash = moved.some((k, i) => k.x < 0 || k.y < 0 || moved.some((o, j) => j !== i && o.x === k.x && o.y === k.y));
      if (!clash) update((k) => ({ ...k, ctls: moved }));
    }
    if (lasso && c) {
      const [l, r] = [Math.min(lasso.x0, lasso.x1), Math.max(lasso.x0, lasso.x1)];
      const [t, b] = [Math.min(lasso.y0, lasso.y1), Math.max(lasso.y0, lasso.y1)];
      if (r - l > 6 || b - t > 6) {
        const inside = c.ctls.filter((k) => (k.x + 0.5) * CELL >= l && (k.x + 0.5) * CELL <= r && (k.y + 0.5) * CELL >= t && (k.y + 0.5) * CELL <= b).map((k) => k.id);
        sel = [...new Set([...sel, ...inside])];
      }
    }
    moving = null; lasso = null;
  }
  const shift = (k: Ctl) => (moving && sel.includes(k.id) ? { x: k.x + moving.dx, y: k.y + moving.dy } : k);

  let rowKind = $state<CtlKind>('knob');
  let rowCount = $state(8);
  function addRow() {
    const y = c && c.ctls.length ? Math.max(...c.ctls.map((k) => k.y)) + 1 : 0;
    const ids = Array.from({ length: rowCount }, () => newId('c'));
    update((k) => ({ ...k, ctls: [...k.ctls, ...ids.map((id, x) => ({ id, kind: rowKind, x, y }))] }));
    sel = ids;
  }
  function deleteSel() {
    const ids = new Set(sel);
    update((k) => ({ ...k, ctls: k.ctls.filter((x) => !ids.has(x.id)), sections: k.sections.map((s) => ({ ...s, ctls: s.ctls.filter((x) => !ids.has(x)) })).filter((s) => s.ctls.length) }));
    sel = [];
  }
  // Live hardware: a control lights while pressed or just moved; faders and knobs show their level.
  const hw = $derived(new Map((inp?.hw ?? []).map((h) => [controlKey(h.device, h.control), h])));
  function live(k: Ctl): { on: boolean; level: number | null } {
    if (!k.control || !c?.device) return { on: false, level: null };
    const h = hw.get(controlKey(c.device, k.control));
    if (!h) return { on: false, level: null };
    const button = k.control.type === 'note' || k.control.type === 'button' || ((k.kind === 'key' || k.kind === 'pad') && k.control.type === 'cc');
    const rel = !!k.mode && k.mode !== 'auto';
    return { on: h.ago < 0.4 || (button && h.value >= 0.5), level: button || rel ? null : h.value };
  }
  const one = $derived(sel.length === 1 ? c?.ctls.find((k) => k.id === sel[0]) ?? null : null);
  const setCtl = (id: string, patch: Partial<Ctl>) => update((k) => ({ ...k, ctls: k.ctls.map((x) => (x.id === id ? { ...x, ...patch } : x)) }));

  // ---- learn -------------------------------------------------------------
  /** Controls still to learn, in order; each control moved goes to the first. */
  let queue = $state<string[]>([]);
  let lastTaken: string | null = null;
  const learn = (on: boolean) => engine.fire({ cmd: 'input_learn', on });
  function learnStart(ids: string[]) {
    if (!c || !ids.length) return;
    const pos = new Map(c.ctls.map((k) => [k.id, k]));
    queue = [...ids].sort((a, b) => pos.get(a)!.y - pos.get(b)!.y || pos.get(a)!.x - pos.get(b)!.x);
    lastTaken = null;
    learn(true);
  }
  function learnStop() { queue = []; learn(false); }
  const keyOf = (d: string, ct: InputControl) => `${d}|${JSON.stringify(ct)}`;
  $effect(() => {
    const l = inp?.learned;
    if (!l || !queue.length) return;
    untrack(() => {
      if (!c) return;
      const key = keyOf(l.device, l.control);
      if (key === lastTaken) return;
      if (c.device && c.device !== l.device) { err = `${l.device} is not this controller's device (${c.device}).`; return; }
      // Already on another control of this controller: skip (a fader sends many messages).
      if (c.ctls.some((k) => k.control && c.device === l.device && JSON.stringify(k.control) === JSON.stringify(l.control))) { lastTaken = key; return; }
      lastTaken = key;
      const id = queue[0];
      const mode: InputMode | undefined = l.mode !== 'auto' ? l.mode : undefined;
      queue = queue.slice(1);
      update((k) => ({ ...k, device: k.device || l.device, ctls: k.ctls.map((x) => (x.id === id ? { ...x, control: l.control, mode, name: x.name || l.name || undefined } : x)) }));
      err = '';
      if (!queue.length) learn(false);
    });
  });
  onDestroy(() => { if (engine.snap?.input?.learning) learn(false); });

  // While this page is open, controller input does nothing in the console;
  // the controls show their section colour (RGB pads) or a dim light, and
  // the selected ones blink. Refreshed every 2 s (the engine drops it after 5).
  const rgb = (h: string) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
  const editLights = $derived(!c?.device ? [] : c.ctls.filter((k) => k.control).map((k) => {
    const col = colorOf(k.id);
    return { device: c.device, control: k.control, ...(col ? { color: rgb(col) } : {}), selected: sel.includes(k.id) };
  }));
  $effect(() => { engine.fire({ cmd: 'input_edit', lights: editLights }); });
  const keepAlive = setInterval(() => engine.fire({ cmd: 'input_edit', lights: $state.snapshot(editLights) }), 2000);
  onDestroy(() => { clearInterval(keepAlive); engine.fire({ cmd: 'input_edit', lights: null }); });

  // ---- sections ----------------------------------------------------------
  const SKINDS: { id: SectionKind; label: string }[] = [{ id: 'strips', label: 'Strips' }, { id: 'bank', label: 'Knob bank' }, { id: 'pads', label: 'Pads' }, { id: 'extras', label: 'Extras' }];
  function findStrips() {
    update((k) => ({ ...k, sections: [...k.sections, ...findSections(k)] }));
  }
  function makeSection(kind: SectionKind) {
    if (!c || !sel.length) return;
    const ids = new Set(sel);
    const top = Math.max(0, ...c.sections.filter((s) => s.kind === 'strips').map((s) => (s.first ?? 1) + stripsOf(c, s).strips.length - 1));
    const s: Section = {
      id: newId('s'), kind, name: SKINDS.find((x) => x.id === kind)!.label, ctls: [...sel],
      ...(kind === 'strips' ? { first: top + 1 } : kind === 'bank' ? { first: Math.max(11, top + 1), plays: 'exec' as const } : kind === 'pads' ? { plays: 'ring' as const } : { extras: {} }),
    };
    update((k) => ({ ...k, sections: [...k.sections.map((x) => ({ ...x, ctls: x.ctls.filter((i) => !ids.has(i)) })).filter((x) => x.ctls.length), s] }));
  }
  const setSection = (id: string, patch: Partial<Section>) => update((k) => ({ ...k, sections: k.sections.map((s) => (s.id === id ? { ...s, ...patch } : s)) }));
  const dropSection = (id: string) => update((k) => ({ ...k, sections: k.sections.filter((s) => s.id !== id) }));

  function rowValue(p: RowPlay, kind: CtlKind): string {
    if (p.plays === 'own') return 'own';
    if (kind === 'knob' || kind === 'encoder') return `fn:${p.func ?? 'speed'}`;
    if (kind === 'key' || kind === 'pad') return `key:${p.key ?? 0}`;
    return 'fader';
  }
  function rowOptions(kind: CtlKind) {
    const own = { value: 'own', label: 'Their own executors' };
    if (kind === 'knob' || kind === 'encoder') return [{ value: 'fn:speed', label: 'Speed of the strip executor' }, { value: 'fn:rate', label: 'Rate of the strip executor' }, { value: 'fn:master', label: 'Master of the strip executor' }, own];
    if (kind === 'key' || kind === 'pad') return [...[0, 1, 2, 3].map((i) => ({ value: `key:${i}`, label: `Key ${i + 1} of the strip executor` })), own];
    return [{ value: 'fader', label: 'Fader of the strip executor' }, own];
  }
  function setRow(s: Section, y: number, v: string, strips: number) {
    let p: RowPlay;
    if (v === 'own') {
      const used = Math.max(0, ...(c?.sections ?? []).filter((x) => x.kind === 'strips').map((x) => (x.first ?? 1) + strips - 1),
        ...Object.values(s.rows ?? {}).map((r) => (r.plays === 'own' ? r.first + strips - 1 : 0)));
      p = { plays: 'own', first: used + 1 };
    } else if (v.startsWith('fn:')) p = { plays: 'strip', func: v.slice(3) as 'speed' | 'rate' | 'master' };
    else if (v.startsWith('key:')) p = { plays: 'strip', key: Number(v.slice(4)) };
    else p = { plays: 'strip' };
    setSection(s.id, { rows: { ...(s.rows ?? {}), [String(y)]: p } });
  }
  const num = (v: string, min = 1, max = 9999) => Math.max(min, Math.min(max, Math.round(Number(v) || min)));
  const pageStr = $derived(`${engine.snap?.state.page ?? 1}`);
  const kindN = (s: Section, y: number) => {
    const ks = c?.ctls.filter((k) => s.ctls.includes(k.id) && k.y === y) ?? [];
    return `${ks.length} ${ks[0]?.kind ?? ''}${ks.length === 1 ? '' : 's'}`;
  };
  const bound = $derived(c ? (show?.input?.bindings ?? []).filter((b) => b.surface === c.id).length : 0);
  const devices = $derived([...new Set([...(inp?.devices ?? []).map((d) => d.name), ...(c?.device ? [c.device] : [])])]);
</script>

<div class="ctl">
  <Window title="Controllers" info="drawn like the hardware" style="width:250px;flex:none">
    <div class="col">
      {#each list as k (k.id)}
        <button type="button" class="tile dev" class:sel={c?.id === k.id && !picking} onclick={() => { selId = k.id; picking = false; sel = []; }}>
          <span class="nm">{k.name}</span>
          <span class="l dim">{k.device || 'screen only'} · {k.sections.filter((s) => s.kind === 'strips').map((s) => `${stripsOf(k, s).strips.length} strips`).join(', ') || 'no strips yet'}</span>
        </button>
      {/each}
      <button type="button" class="tile c sm" class:sel={picking} onclick={() => (picking = !picking)}>+ New controller</button>
      <div class="hint dim">Draw your controller once: its knobs, faders and keys where they sit. Columns become strips (one executor each), the rest knob banks, pads and extras. The Playbacks window then shows the strips in the same order.</div>
    </div>
  </Window>

  {#if picking || !c}
    <Window title="New controller" info="start from one Pult knows, or draw your own" style="flex:1">
      <div class="tpl">
        {#each TEMPLATES as t (t.id)}
          {@const dev = t.match ? (inp?.devices ?? []).find((d) => d.name.toLowerCase().includes(t.match)) : null}
          <button type="button" class="tile tp" onclick={() => add(t)}>
            <span class="row"><span class="nm">{t.name}</span>{#if dev}<span class="m pb">{dev.online ? 'plugged in' : 'seen'}</span>{/if}</span>
            <span class="l dim2">{t.note}</span>
          </button>
        {/each}
      </div>
    </Window>
  {:else}
    <Window title={c.name} info="{c.device || 'no device'} · {bound} binding{bound === 1 ? '' : 's'} · controller input paused while this page is open" style="flex:1">
      {#snippet right()}<button type="button" class="tile c xs" class:warn={delArmed} onclick={remove}>{delArmed ? 'Tap again: delete' : 'Delete controller'}</button>{/snippet}
      <div class="ed">
        <div class="bar">
          <input class="nmi" value={c.name} aria-label="Controller name" onchange={(e) => update((k) => ({ ...k, name: e.currentTarget.value || k.name }))} />
          <Select label="Device" value={c.device} placeholder="Screen only" onchange={(v) => update((k) => ({ ...k, device: v }))}
            options={[{ value: '', label: 'Screen only (no hardware)' }, ...devices.map((d) => ({ value: d, label: d }))]} />
          <span class="sp"></span>
          {#each [{ id: 'select', label: 'Select' }, ...KINDS] as t}
            <button type="button" class="tile c xs" class:sel={tool === t.id} onclick={() => (tool = t.id as typeof tool)}>{t.id === 'select' ? '⬚ Select' : `+ ${t.label}`}</button>
          {/each}
        </div>
        <div class="bar">
          <span class="dim">Add a row of</span>
          <input class="n" type="number" min="1" max="32" bind:value={rowCount} aria-label="How many" data-calc="off" />
          <Select label="Kind" value={rowKind} onchange={(v) => (rowKind = v)} options={KINDS.map((k) => ({ value: k.id, label: `${k.label}s` }))} />
          <button type="button" class="tile c xs" onclick={addRow}>Add row</button>
          <span class="sp"></span>
          {#if queue.length}
            <span class="m wait">Move: {label(c.ctls.find((k) => k.id === queue[0])!)} ({queue.length} left)</span>
            <button type="button" class="tile c xs" onclick={() => { queue = queue.slice(1); if (!queue.length) learn(false); }}>Skip</button>
            <button type="button" class="tile c xs" onclick={learnStop}>Stop learning</button>
          {:else}
            <button type="button" class="tile c xs" disabled={!c.ctls.length} onclick={() => learnStart(sel.length ? sel : c.ctls.filter((k) => !k.control).map((k) => k.id))}>
              {sel.length ? `Learn ${sel.length} selected` : 'Learn in order'}</button>
          {/if}
        </div>
        <div class="board-wrap">
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div class="board" bind:this={board} style="width:{cols * CELL}px;height:{rows * CELL}px;--cell:{CELL}px" class:place={tool !== 'select'}
            onpointerdown={boardDown} onpointermove={boardMove} onpointerup={boardUp} onpointercancel={boardUp}>
            {#each c.ctls as k (k.id)}
              {@const p = shift(k)}
              {@const lv = live(k)}
              <div class="cx {k.kind}" class:lit={lv.on} class:sel={sel.includes(k.id)} class:learn={queue[0] === k.id} class:unl={!k.control && !!c.device}
                style="left:{p.x * CELL + 2}px;top:{p.y * CELL + 2}px;--sc:{colorOf(k.id) || '#3a3a3a'}">
                {#if lv.level != null}<i class="lvl" style="height:{lv.level * 100}%"></i>{/if}
                <span class="ic"></span>
                <span class="m cl">{label(k)}</span>
                <span class="m cc">{k.control ? controlLabel(k.control) : c.device ? '?' : ''}</span>
              </div>
            {/each}
            {#if lasso}<div class="lasso" style="left:{Math.min(lasso.x0, lasso.x1)}px;top:{Math.min(lasso.y0, lasso.y1)}px;width:{Math.abs(lasso.x1 - lasso.x0)}px;height:{Math.abs(lasso.y1 - lasso.y0)}px"></div>{/if}
          </div>
        </div>
        <div class="bar">
          {#if sel.length}
            <span class="dim">{sel.length} selected · make</span>
            {#each SKINDS as s}<button type="button" class="tile c xs" onclick={() => makeSection(s.id)}>{s.label}</button>{/each}
            <button type="button" class="tile c xs warnb" onclick={deleteSel}>Delete</button>
            {#if one}
              <span class="sp"></span>
              <input class="nmi" value={one.name ?? ''} placeholder={label(one)} aria-label="Control name" onchange={(e) => setCtl(one.id, { name: e.currentTarget.value || undefined })} />
              {#if one.kind === 'encoder' || one.kind === 'knob'}
                <Select label="Mode" value={one.mode ?? 'auto'} onchange={(v) => setCtl(one.id, { mode: v === 'auto' ? undefined : v })}
                  options={MODES.filter((m) => m.for.includes('encoder')).map((m) => ({ value: m.id, label: m.id === 'auto' ? 'Absolute' : m.label }))} />
              {/if}
              {#if one.control}<button type="button" class="tile c xs" onclick={() => setCtl(one.id, { control: undefined })}>Forget {controlLabel(one.control)}</button>{/if}
            {/if}
          {:else}
            <span class="dim">Tap a control, or drag a box around several. Drag to move. Pick a + tool to place controls.</span>
          {/if}
        </div>
        {#if err}<div class="hint err">{err}</div>{/if}
      </div>
    </Window>

    <Window title="Sections" info="what each part plays · page {pageStr}" style="width:360px;flex:none">
      {#snippet right()}<button type="button" class="tile c xs" disabled={!c.ctls.some((k) => secOf(k.id) < 0)} onclick={findStrips}>Find strips</button>{/snippet}
      <div class="col">
        {#each c.sections as s, i (s.id)}
          <div class="sec" style="--sc:{PALETTE[i % PALETTE.length]}">
            <div class="sh">
              <button type="button" class="sw" aria-label="Select its controls" onclick={() => (sel = [...s.ctls])}></button>
              <input class="sn" value={s.name} aria-label="Section name" onchange={(e) => setSection(s.id, { name: e.currentTarget.value || s.name })} />
              <span class="m dim">{SKINDS.find((x) => x.id === s.kind)?.label}</span>
              <button type="button" class="x" aria-label="Remove section" onclick={() => dropSection(s.id)}>✕</button>
            </div>
            {#if s.kind === 'strips'}
              {@const v = stripsOf(c, s)}
              <div class="kv">
                <span class="dim">Strips</span>
                <span class="row2"><span class="m">{v.strips.length} · executors</span>
                  <input class="n" type="number" min="1" max="100" value={s.first ?? 1} aria-label="First executor" data-calc="off" onchange={(e) => setSection(s.id, { first: num(e.currentTarget.value, 1, 100) })} />
                  <span class="m">– {(s.first ?? 1) + v.strips.length - 1}</span></span>
                {#each stripRows(c, s) as r (r.y)}
                  <span class="dim">{kindN(s, r.y)}</span>
                  <span class="row2">
                    <Select label="Row plays" value={rowValue(r.play, r.kind)} onchange={(val) => setRow(s, r.y, val, v.strips.length)} options={rowOptions(r.kind)} />
                    {#if r.play.plays === 'own'}
                      {@const f = r.play.first}
                      <input class="n" type="number" min="1" max="999" value={f} aria-label="First executor of the row" data-calc="off"
                        onchange={(e) => setSection(s.id, { rows: { ...(s.rows ?? {}), [String(r.y)]: { plays: 'own', first: num(e.currentTarget.value, 1, 999) } } })} />
                    {/if}
                  </span>
                {/each}
              </div>
            {:else if s.kind === 'bank'}
              <div class="kv">
                <span class="dim">Plays</span>
                <Select label="Bank plays" value={s.plays ?? 'exec'} onchange={(v) => setSection(s.id, { plays: v })}
                  options={[{ value: 'exec', label: 'Executors (knob = fader, key = key 1)' }, { value: 'encoders', label: 'Encoder bar (encoders 1-6)' }, { value: 'focus', label: 'Focused value' }]} />
                {#if (s.plays ?? 'exec') !== 'focus'}
                  <span class="dim">First</span>
                  <input class="n" type="number" min="1" max="999" value={s.first ?? 11} aria-label="First" data-calc="off" onchange={(e) => setSection(s.id, { first: num(e.currentTarget.value, 1, 999) })} />
                {/if}
              </div>
            {:else if s.kind === 'pads'}
              <div class="kv">
                <span class="dim">Plays</span>
                <Select label="Pads play" value={s.plays ?? 'ring'} onchange={(v) => setSection(s.id, { plays: v })}
                  options={[{ value: 'ring', label: 'The ring (button executors, movable)' }, { value: 'exec', label: 'Fixed button executors' }]} />
                {#if s.plays === 'exec'}
                  <span class="dim">From</span>
                  <input class="n" type="number" min="101" max="9999" value={s.first ?? 101} aria-label="First button executor" data-calc="off" onchange={(e) => setSection(s.id, { first: num(e.currentTarget.value, 101) })} />
                {/if}
              </div>
            {:else}
              <div class="kv">
                {#each s.ctls as id (id)}
                  {@const k = c.ctls.find((x) => x.id === id)}
                  {#if k}
                    <span class="dim ell">{label(k)}</span>
                    <Select label="Plays" value={s.extras?.[id] ?? 'none'} onchange={(v) => setSection(s.id, { extras: { ...(s.extras ?? {}), [id]: v as ExtraPlay } })}
                      options={extraPlays(k.kind !== 'key' && k.kind !== 'pad', KEY_LABELS).map((x) => ({ value: x.id, label: x.label }))} />
                  {/if}
                {/each}
              </div>
            {/if}
          </div>
        {:else}
          <div class="hint dim">No sections yet. Find strips takes every column with a fader or knob; or select controls and make a section from them (a knob bank that is not a strip, a pad grid, extras).</div>
        {/each}
      </div>
    </Window>
  {/if}
</div>

<style>
  .ctl { flex: 1; min-height: 0; display: flex; gap: 2px; }
  .col { display: flex; flex-direction: column; gap: 2px; padding: 3px; }
  .dev { min-height: 54px; padding: 6px 10px; display: flex; flex-direction: column; align-items: flex-start; gap: 2px; text-align: left; }
  .nm { font-size: 13px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .l { font-size: 11px; }
  .dim2 { color: #a8a8a8; }
  .hint { padding: 8px; font-size: 11px; line-height: 1.5; }
  .err { color: var(--warn); }
  .sm { height: 34px; font-size: 12px; }
  .xs { height: 28px; font-size: 11px; padding: 0 8px; }
  .tile.warn { border-color: var(--red, #e5484d); color: var(--red, #e5484d); }
  .warnb { color: #e58b8b; }
  button:disabled { opacity: .4; cursor: default; }
  input { height: 28px; background: #101010; border: 1px solid var(--tile-line); color: var(--bright); border-radius: 2px; padding: 0 6px; font: inherit; font-size: 12px; min-width: 0; }
  input.n { width: 56px; }
  .nmi { width: 180px; }
  .tpl { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 2px; padding: 3px; }
  .tp { min-height: 76px; padding: 8px 10px; display: flex; flex-direction: column; align-items: flex-start; gap: 4px; text-align: left; }
  .tp .row { display: flex; justify-content: space-between; width: 100%; gap: 8px; }
  .ed { display: flex; flex-direction: column; gap: 4px; padding: 4px; min-height: 100%; }
  .bar { display: flex; flex-wrap: wrap; align-items: center; gap: 4px; font-size: 12px; }
  .bar :global(.sel-field), .kv :global(button) { min-width: 0; }
  .sp { flex: 1; }
  .wait { color: #e2b93b; font-size: 12px; animation: pulse 1.4s ease-in-out infinite; }
  @keyframes pulse { 50% { opacity: .5; } }
  .board-wrap { flex: 1; min-height: 200px; overflow: auto; background: #0e0e0e; border: 1px solid #262626; border-radius: 2px; }
  .board { position: relative; touch-action: none; user-select: none;
    background-image: linear-gradient(#1a1a1a 1px, transparent 1px), linear-gradient(90deg, #1a1a1a 1px, transparent 1px); background-size: var(--cell) var(--cell); }
  .board.place { cursor: copy; }
  .cx { position: absolute; width: calc(var(--cell) - 4px); height: calc(var(--cell) - 4px); border: 1px solid #333; border-left: 3px solid var(--sc); border-radius: 3px; background: #1c1c1c;
    display: flex; flex-direction: column; align-items: center; justify-content: space-between; padding: 2px 1px; box-sizing: border-box; overflow: hidden; cursor: grab; }
  .cx.lit { border-color: #f0c040; box-shadow: 0 0 10px rgba(240, 192, 64, .55); }
  .cx.lit .ic { background: #f0c040 !important; border-color: #f0c040 !important; box-shadow: none !important; }
  .lvl { position: absolute; left: 0; right: 0; bottom: 0; background: rgba(240, 192, 64, .16); border-top: 1px solid rgba(240, 192, 64, .6); pointer-events: none; }
  .cx.sel { border-color: var(--sel-line); background: var(--sel-bg); border-left-color: var(--sc); }
  .cx.learn { border-color: #e2b93b; box-shadow: 0 0 0 1px #e2b93b; animation: pulse 1.2s ease-in-out infinite; }
  .cx.unl .cc { color: #a86a3a; }
  .ic { width: 18px; height: 18px; flex: none; }
  .knob .ic, .encoder .ic { border-radius: 50%; border: 2px solid #777; background: #2a2a2a; }
  .encoder .ic { border-style: dotted; }
  .fader .ic { width: 6px; height: 20px; background: #333; border-radius: 2px; box-shadow: inset 0 -8px 0 #888; }
  .key .ic { width: 22px; height: 12px; border-radius: 2px; background: #3a3a3a; border: 1px solid #555; }
  .pad .ic { width: 20px; height: 20px; border-radius: 3px; background: #33302a; border: 1px solid #6b5a24; }
  .cl { font-size: 8px; color: #ddd; white-space: nowrap; max-width: 100%; overflow: hidden; text-overflow: ellipsis; }
  .cc { font-size: 7.5px; color: #8a8a8a; white-space: nowrap; }
  .lasso { position: absolute; border: 1px dashed var(--sel-line); background: color-mix(in srgb, var(--sel-line) 12%, transparent); pointer-events: none; }
  .sec { border: 1px solid #2a2a2a; border-left: 3px solid var(--sc); border-radius: 2px; background: #151515; padding: 6px; display: flex; flex-direction: column; gap: 6px; }
  .sh { display: flex; align-items: center; gap: 6px; }
  .sw { width: 16px; height: 16px; border-radius: 3px; background: var(--sc); border: 0; flex: none; }
  .sn { flex: 1; height: 26px; }
  .x { background: none; border: 0; color: #888; font-size: 12px; }
  .kv { display: grid; grid-template-columns: 92px 1fr; gap: 4px 8px; align-items: center; font-size: 12px; }
  .row2 { display: flex; align-items: center; gap: 4px; min-width: 0; }
  .ell { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
</style>
