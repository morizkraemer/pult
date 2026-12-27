<script lang="ts">
  // A surface (Menu > Surfaces) drawn in its shape: one tile per
  // executor where its controls sit (a fader with its key, a knob with its
  // key, a key), extras as small buttons. Used by the Playbacks window and
  // the playback bar. All surfaces follow the current page.
  // display 'controls': faders, dials and keys; 'info': display only, one
  // label tile per executor (no keys or knobs); 'labels': one slim tile
  // per executor (drag up/down on a fader or knob tile to move it).
  // The ring surface (the Buttons surface) draws the controller rings and
  // lets them be dragged by their tag.
  import { tick } from 'svelte';
  import { engine } from '../lib/engine.svelte';
  import { execView, type ExecView } from '../lib/executors';
  import { extraLabel, firstSlot, PALETTE, surfaceGrid, type Controller } from '../lib/controllers';
  import { COMMAND_KEYS, CONTROLLER_KEYS } from '../lib/commandKeys';
  import { dragRing, gridWidth, ringDrag, ringFirst, rings, type ShownRing } from '../lib/ring.svelte';
  import { rights } from '../lib/rights.svelte';
  import { ui } from '../lib/ui.svelte';
  import AssignList from './AssignList.svelte';
  import { execKeys, keyLabel, keysFor, speedMasterOf } from '../lib/executors';
  import type { Assignment, KeyFunction } from '../lib/types';
  import { openExecutor } from '../lib/executorPopup';
  import ExecutorStrip from './ExecutorStrip.svelte';
  import KnobExec from './KnobExec.svelte';
  import InfoTile from './InfoTile.svelte';
  import StripKey from './StripKey.svelte';
  import { spreadKind, spreadOwner } from '../lib/spread';
  import { displayOf } from '../lib/execDisplay';
  import { TAP_SLOP } from '../lib/drag';
  import Icon from './Icon.svelte';

  // narrow: executors under 84 layout px (slim faders, tile knobs); tiny: under 56 (keys drop the name).
  // shape: preview in the Surfaces editor, empty faders still look like faders.
  let { surface, display = 'controls', narrow = false, tiny = false, shape = false }: { surface: Controller; display?: 'controls' | 'labels' | 'info'; narrow?: boolean; tiny?: boolean; shape?: boolean } = $props();

  const snap = $derived(engine.snap);
  const page = $derived(snap?.state.page ?? 1);
  const g = $derived(surfaceGrid(surface));
  let w = $state(0), h = $state(0);
  const views = $derived(new Map(engine.show ? g.execs.map((e) => [e.slot, execView(engine.show!, snap, page, e.slot)]) : []));
  // Labels: each executor one tile on the row of its fader / knob (or key);
  // rows that don't fit (26 px each) go, keys first, then knobs.
  const anchorRow = (e: (typeof g.execs)[number]) => g.ys.indexOf((e.main ?? e.key)!.y);
  const labelRows = $derived.by(() => {
    const used = [...new Set(g.execs.map(anchorRow))].sort((a, b) => a - b);
    const fit = Math.max(1, Math.floor((h || 9999) / (display === 'info' ? 34 : 26)));
    const rank = (r: number) => ({ fader: 0, knob: 1, key: 2 })[g.rowKind[r]];
    const keep = new Set([...used].sort((a, b) => rank(a) - rank(b) || a - b).slice(0, fit));
    return used.filter((r) => keep.has(r));
  });
  const slim = $derived(display === 'labels' || display === 'info');
  const placed = $derived(slim
    ? g.execs.filter((e) => labelRows.includes(anchorRow(e))).map((e) => ({ ...e, row: labelRows.indexOf(anchorRow(e)), rows: 1, col: g.xs.indexOf((e.main ?? e.key)!.x), cols: 1 }))
    : g.execs);
  // Controls: rows share the height in proportion to what each needs (callers switch to labels when it is short).
  const rowsCss = $derived(slim ? `repeat(${labelRows.length}, minmax(0, 1fr))` : g.rowPx.map((px) => `minmax(0, ${px}fr)`).join(' '));
  const colsCss = $derived(`repeat(${g.xs.length}, minmax(0, 1fr))`);
  const area = (r: { row: number; col: number; rows?: number; cols?: number }) =>
    `grid-row:${r.row + 1} / span ${r.rows ?? 1};grid-column:${r.col + 1} / span ${r.cols ?? 1}`;

  // The same sequence on several executors: a rail in one colour on each, so they read as one.
  const rails = $derived.by(() => {
    const count = new Map<number, number>();
    for (const x of views.values()) if (x.sequence != null) count.set(x.sequence, (count.get(x.sequence) ?? 0) + 1);
    return (x: ExecView | undefined) => (x?.sequence != null && (count.get(x.sequence) ?? 0) > 1 ? PALETTE[(x.sequence + 2) % PALETTE.length] : '');
  });

  // Spread: executors stacked in one column that hold the same sequence (or
  // speed master, or the rate master) draw as one tile (one frame and name;
  // the ones under the top show only their key function). Each stays its own
  // executor with its own settings.
  type Run = { col: number; row: number; rows: number; hue: number; slots: number[]; owner: number };
  const kindAt = (slot: number) => spreadKind(views.get(slot)?.exec?.assignment);
  const spread = $derived.by(() => {
    const runs: Run[] = [], body = new Set<number>(), inRun = new Set<number>();
    const byCol = new Map<number, typeof placed>();
    for (const e of placed) if (e.cols === 1) byCol.set(e.col, [...(byCol.get(e.col) ?? []), e]);
    for (const list of byCol.values()) {
      list.sort((a, b) => a.row - b.row);
      let run: typeof list = [];
      const flush = () => {
        if (run.length > 1) {
          const a = run[0], z = run[run.length - 1];
          // One display per spread, on its fader (else its top executor); the others show only their control.
          const owner = spreadOwner(run)!.slot;
          runs.push({ col: a.col, row: a.row, rows: z.row + z.rows - a.row, hue: kindAt(a.slot)!.hue, slots: run.map((e) => e.slot), owner });
          // Others in the spread have no display unless one is set for them (Executor settings > Display).
          run.forEach((e) => {
            inRun.add(e.slot);
            const id = views.get(e.slot)?.exec?.id;
            if (displayOf(engine.show, id, e.slot === owner ? 'name' : 'none') === 'none' && (e.kind !== 'key' || e.slot !== owner)) body.add(e.slot);
          });
        }
        run = [];
      };
      for (const e of list) {
        const seq = kindAt(e.slot)?.id ?? null;
        const prev = run[run.length - 1];
        if (prev && seq != null && seq === kindAt(prev.slot)?.id && e.row === prev.row + prev.rows) run.push(e);
        else { flush(); if (seq != null) run = [e]; }
      }
      flush();
    }
    return { runs, body, inRun };
  });
  // Display only: a spread is one display, on its top executor, over the whole run.
  const infoArea = (e: (typeof placed)[number]) => {
    const r = spread.runs.find((q) => q.owner === e.slot);
    return r ? { row: r.row, col: r.col, rows: r.rows, cols: 1 } : e;
  };
  // Display only: a map of the hardware under the tile (Moriz, canvas
  // 5JpQ4S7mMz9wuDD2Wt44q3 P2): one line per control of the executor (or of
  // every member of its spread), in console order, top to bottom, a fader's
  // key under or over it as on the surface. Read-only.
  const FADER_FN: Record<string, string> = { master: 'Master', crossfade: 'X-Fade', temp: 'Temp', rate: 'Rate', speed: 'Speed' };
  function controlMap(e: Item): { kind: 'fader' | 'knob' | 'key'; text: string }[] {
    const r = spread.runs.find((q) => q.owner === e.slot);
    const members = (r ? placed.filter((p) => r.slots.includes(p.slot)) : [e]).sort((a, b) => a.row - b.row);
    return members.flatMap((m) => {
      const v = views.get(m.slot), ex = v?.exec;
      if (!ex || ex.assignment === 'empty') return [];
      const a = ex.assignment;
      const fn = speedMasterOf(a) != null ? 'Speed' : a === 'rate_master' ? 'Rate' : a === 'grand_master' ? 'Grand' : FADER_FN[ex.fader] ?? 'Master';
      const ctls: { y: number; kind: 'fader' | 'knob' | 'key'; text: string }[] = [];
      if (m.main && m.kind !== 'key') ctls.push({ y: m.main.y, kind: m.kind, text: `${fn} ${Math.round((v?.level ?? 0) * 100)}` });
      if (m.key) ctls.push({ y: m.key.y, kind: 'key', text: keyLabel(execKeys(ex)[0]) });
      return ctls.sort((p, q) => p.y - q.y).map(({ kind, text }) => ({ kind, text }));
    });
  }
  /** The key a new member of a spread gets: the next of its kind's keys not yet used by that spread's executors here. */
  function nextKey(id: string, used: string[]): KeyFunction {
    const k = g.execs.map((x) => kindAt(x.slot)).find((q) => q?.id === id)!;
    return k.keys.find((o) => !used.includes(o)) ?? k.fallback;
  }
  const usedKeys = (id: string) => g.execs.filter((x) => kindAt(x.slot)?.id === id).flatMap((x) => execKeys(views.get(x.slot)?.exec ?? null)) as string[];
  /** An empty slot right under or over a sequence / speed master executor in its column: offer to spread it onto it. */
  function spreadOffer(slot: number): { name: string; a: Assignment; id: string; keys: KeyFunction[] } | null {
    const e = g.execs.find((x) => x.slot === slot);
    if (!e) return null;
    const near = g.execs.filter((x) => x.col === e.col && x.cols === 1 && (x.row + x.rows === e.row || e.row + e.rows === x.row));
    const n = near.map((x) => views.get(x.slot)).find((v) => spreadKind(v?.exec?.assignment));
    if (!n?.exec) return null;
    const id = spreadKind(n.exec.assignment)!.id;
    return { name: n.name, a: n.exec.assignment, id, keys: [nextKey(id, usedKeys(id))] };
  }

  // Setup mode: drag the top or bottom edge of a sequence's tile over the
  // slots above / below it in its column to spread it (MA3 drags an
  // executor wider; here it goes down the strip). Dragging back takes them off.
  type Item = (typeof placed)[number];
  const runOf = (slot: number) => spread.runs.find((r) => r.slots.includes(slot));
  const edgeOf = (e: Item, x: ExecView | undefined) => {
    if (!x?.exec || !spreadKind(x.exec.assignment)) return { top: false, bottom: false };
    const r = runOf(e.slot);
    // Display only draws a spread as one tile on its owner, over the whole run: both handles go there.
    if (r && display === 'info' && r.owner === e.slot) return { top: true, bottom: true };
    return { top: !r || r.slots[0] === e.slot, bottom: !r || r.slots[r.slots.length - 1] === e.slot };
  };
  // Where a slot sits on screen. Display only doesn't draw the lower members of a
  // spread (one tile covers the run), so their box comes from the grid rows.
  function slotBox(p: Item): { top: number; bottom: number; height: number } | null {
    const box = el?.querySelector(`[data-slot="${p.slot}"]`)?.getBoundingClientRect();
    if (box && !(display === 'info' && spread.inRun.has(p.slot))) return box;
    if (!el || !slim || !labelRows.length) return box ?? null;
    const r = el.getBoundingClientRect(), cs = getComputedStyle(el), gap = parseFloat(cs.rowGap) || 0;
    const pt = parseFloat(cs.paddingTop) || 0, pb = parseFloat(cs.paddingBottom) || 0;
    const ch = (r.height - pt - pb - gap * (labelRows.length - 1)) / labelRows.length;
    const top = r.top + pt + p.row * (ch + gap);
    return { top, bottom: top + ch * p.rows + gap * (p.rows - 1), height: ch * p.rows + gap * (p.rows - 1) };
  }
  let drag = $state<{ id: string; a: Assignment; hue: number; col: number; fixed: number; slots: number[]; span: { row: number; rows: number }; add: number[]; drop: number[]; bad: boolean } | null>(null);
  function startDrag(ev: PointerEvent, e: Item, side: 'top' | 'bottom') {
    ev.preventDefault(); ev.stopPropagation();
    const x = views.get(e.slot)!;
    const kind = spreadKind(x.exec!.assignment)!;
    const r = runOf(e.slot);
    const members = r ? placed.filter((p) => r.slots.includes(p.slot)) : [e];
    // The far end stays put; the dragged edge follows the pointer.
    const fixedItem = side === 'bottom' ? members[0] : members[members.length - 1];
    const col = placed.filter((p) => p.col === e.col && p.cols === 1).sort((a, b) => a.row - b.row);
    const move = (m: PointerEvent) => {
      // The farthest slot in the drag direction whose middle the pointer passed.
      let at = fixedItem;
      for (const p of col) {
        const box = slotBox(p);
        if (!box) continue;
        if (side === 'bottom' && p.row > at.row && m.clientY >= box.top + box.height / 2) at = p;
        if (side === 'top' && p.row < fixedItem.row && m.clientY <= box.bottom - box.height / 2 && (at === fixedItem || p.row < at.row)) at = p;
      }
      const lo = Math.min(fixedItem.row, at.row), hi = Math.max(fixedItem.row + fixedItem.rows, at.row + at.rows);
      const inside = col.filter((p) => p.row >= lo && p.row + p.rows <= hi);
      const bad = inside.some((p) => { const v = views.get(p.slot); return !!v?.exec && v.exec.assignment !== 'empty' && kindAt(p.slot)?.id !== kind.id; });
      drag = { id: kind.id, a: x.exec!.assignment, hue: kind.hue, col: e.col, fixed: fixedItem.slot, slots: inside.map((p) => p.slot), span: { row: lo, rows: hi - lo }, bad,
        add: inside.filter((p) => kindAt(p.slot)?.id !== kind.id).map((p) => p.slot),
        drop: members.filter((p) => !inside.includes(p)).map((p) => p.slot) };
    };
    const up = () => {
      window.removeEventListener('pointermove', move); window.removeEventListener('pointerup', up);
      const d = drag; drag = null;
      if (!d || d.bad || (!d.add.length && !d.drop.length)) return;
      const used = usedKeys(d.id);
      const edits = [
        ...d.add.map((slot) => { const k = nextKey(d.id, used); used.push(k); return { op: 'assign', page, slot, assignment: d.a, fader: 'master', keys: [k] }; }),
        ...d.drop.map((slot) => ({ op: 'clear_slot', page, slot })),
      ];
      engine.send({ cmd: 'edit_batch', edits } as never).catch(() => {});
    };
    move(ev);
    window.addEventListener('pointermove', move); window.addEventListener('pointerup', up);
  }

  // An extra tapped on screen does what its control does (command keys, pages, blackout).
  function extraTap(p: string) {
    if (p.startsWith('key:')) [...COMMAND_KEYS, ...CONTROLLER_KEYS].find((k) => k.l === p.slice(4))?.act();
    else if (p === 'page_next' || p === 'page_prev') engine.fire({ cmd: 'page', page: Math.max(1, page + (p === 'page_next' ? 1 : -1)) });
    else if (p.startsWith('page:')) engine.fire({ cmd: 'page', page: Number(p.slice(5)) });
    else if (p === 'blackout') engine.fire({ cmd: 'blackout', on: !snap?.state.blackout });
  }
  const tappable = (p: string) => p.startsWith('key:') || p.startsWith('page') || p === 'blackout';

  // Rings: only on the surface they move on.
  const isRing = $derived(firstSlot(surface) === ringFirst(engine.show?.input));
  const ringList = $derived(isRing ? rings(engine.show).filter((r) => r.area === 'buttons') : []);
  const grid = $derived(gridWidth(engine.show?.input));
  let el = $state<HTMLDivElement>();
  let boxes = $state<{ r: ShownRing; left: number; top: number; width: number; height: number }[]>([]);
  $effect(() => {
    void [w, h, views, display];
    const list = ringList;
    tick().then(() => {
      if (!el) return;
      const base = el.getBoundingClientRect();
      boxes = list.flatMap((r) => {
        const rects: DOMRect[] = [];
        for (let i = 0; i < r.rows; i++) for (let j = 0; j < r.cols; j++) {
          const at = el!.querySelector<HTMLElement>(`[data-bslot="${r.origin + i * grid + j}"]`);
          if (at) rects.push(at.getBoundingClientRect());
        }
        if (!rects.length) return [];
        const l = Math.min(...rects.map((x) => x.left)), t = Math.min(...rects.map((x) => x.top));
        return [{ r, left: l - base.left, top: t - base.top, width: Math.max(...rects.map((x) => x.right)) - l, height: Math.max(...rects.map((x) => x.bottom)) - t }];
      });
    });
  });

  // Setup mode, empty slot: Pult's dropdown list of what it can hold
  // (sequences first, then masters); typing filters, the list scrolls.
  // Setup mode: drag an executor onto another slot to move it there (onto
  // a taken one = the two swap), the same as Move Executor a At b /swap.
  let mv = $state<{ from: number; to: number | null; x: number; y: number; on: boolean } | null>(null);
  let mvClick = false;
  function startMove(ev: PointerEvent, slot: number) {
    if (!rights.canProgram || ev.button > 0) return;
    const x0 = ev.clientX, y0 = ev.clientY;
    mv = { from: slot, to: null, x: x0, y: y0, on: false };
    const move = (e: PointerEvent) => {
      if (!mv) return;
      const on = mv.on || Math.hypot(e.clientX - x0, e.clientY - y0) > TAP_SLOP;
      const hit = on ? (document.elementFromPoint(e.clientX, e.clientY) as HTMLElement | null)?.closest<HTMLElement>('[data-slot]') : null;
      const to = hit && el?.contains(hit) ? Number(hit.dataset.slot) : null;
      mv = { ...mv, on, to: to === mv.from ? null : to, x: e.clientX, y: e.clientY };
    };
    const up = () => {
      window.removeEventListener('pointermove', move);
      window.removeEventListener('pointerup', up);
      window.removeEventListener('pointercancel', up);
      const m = mv; mv = null;
      if (!m?.on) return;
      mvClick = true; setTimeout(() => (mvClick = false), 0);
      if (m.to != null) void ui.run(`Move Executor ${page}.${m.from} At Executor ${page}.${m.to}${views.get(m.to)?.exec ? " /swap" : ""}`, true);
    };
    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', up);
    window.addEventListener('pointercancel', up);
  }
  let assignAt = $state<{ slot: number; at: DOMRect } | null>(null);
  const openAssign = (slot: number, at: DOMRect) => { assignAt = { slot, at }; };
</script>

<div class="sv" class:labels={slim} bind:this={el} bind:clientWidth={w} bind:clientHeight={h}
  style="grid-template-columns:{colsCss};grid-template-rows:{rowsCss}">
  {#each spread.runs as r (r.slots[0])}
    <div class="spread" style="{area(r)};--sc:{PALETTE[(r.hue + 2) % PALETTE.length]}"><span class="sn">{page}.{r.slots[0]}–{r.slots[r.slots.length - 1]}</span></div>
  {/each}
  {#each placed as e (e.slot)}
    {@const x = views.get(e.slot)}
    {#if x && !(display === 'info' && spread.body.has(e.slot))}
      <div class="ex {e.kind}" class:grp={e.kind !== 'key' && !!e.key && !spread.inRun.has(e.slot)} class:inrun={spread.inRun.has(e.slot)} class:body={spread.body.has(e.slot)} class:rfirst={spread.runs.some((r) => r.slots[0] === e.slot)} class:rlast={spread.runs.some((r) => r.slots[r.slots.length - 1] === e.slot) || (display === 'info' && spread.inRun.has(e.slot))} style="{area(display === 'info' ? infoArea(e) : e)};--rail:{(!spread.inRun.has(e.slot) && rails(x)) || 'transparent'}" data-bslot={isRing && e.kind === 'key' ? e.slot : undefined} data-slot={e.slot}>
        {#if display === 'info'}<InfoTile {x} {page} kind={e.kind} map={controlMap(e)} />
        {:else if display === 'labels'}
          {#if e.kind === 'key'}<StripKey {x} {page} small={tiny} keyOnly={spread.body.has(e.slot)} />
          {:else}<KnobExec {x} {page} look="tile" size="S" noKey={!e.key} fader={e.kind === 'fader'} bare={spread.body.has(e.slot)} />{/if}
        {:else if e.kind === 'fader'}<ExecutorStrip {x} {page} keysShown={e.key ? 1 : 0} {narrow} {shape} keyBelow={!!e.key && !!e.main && e.key.y > e.main.y} bare={spread.body.has(e.slot)} />
        {:else if e.kind === 'knob'}<KnobExec {x} {page} look={narrow ? 'tile' : 'dial'} size={narrow ? 'S' : 'M'} noKey={!e.key} bare={spread.body.has(e.slot)} />
        {:else}<StripKey {x} {page} small={tiny} keyOnly={spread.body.has(e.slot)} />{/if}
        {#if ui.execSetup && !shape}
          <!-- Setup mode (gear in the title bar): a tap opens this executor's settings. -->
          <button type="button" class="setup" class:empty={!x.exec} class:mvfrom={mv?.on && mv.from === e.slot} class:mvto={mv?.on && mv.to === e.slot}
            aria-label="{x.exec ? 'Settings of' : 'Assign to'} executor {page}.{e.slot}; drag to move it"
            onpointerdown={(ev) => { if (x.exec) startMove(ev, e.slot); }}
            onclick={(ev) => { if (mvClick) return; if (x.exec) openExecutor(x.exec.id); else openAssign(e.slot, ev.currentTarget.getBoundingClientRect()); }}>{#if !x.exec}<span class="pl">+</span>{/if}</button>
          {@const ed = edgeOf(e, x)}
          {#if ed.top}<span class="edge top" role="slider" tabindex="-1" aria-label="Spread up" aria-valuenow={e.slot} onpointerdown={(ev) => startDrag(ev, e, 'top')}></span>{/if}
          {#if ed.bottom}<span class="edge bottom" role="slider" tabindex="-1" aria-label="Spread down" aria-valuenow={e.slot} onpointerdown={(ev) => startDrag(ev, e, 'bottom')}></span>{/if}
        {/if}
      </div>
    {/if}
  {/each}
  {#if mv?.on}<div class="mvghost" style="left:{mv.x}px;top:{mv.y}px">{page}.{mv.from} {mv.to != null ? `→ ${page}.${mv.to}${views.get(mv.to)?.exec ? ' (swap)' : ''}` : '→ drop on an executor'}</div>{/if}
  {#if drag}
    <div class="dragspan" class:bad={drag.bad} style="grid-row:{drag.span.row + 1} / span {drag.span.rows};grid-column:{drag.col + 1};--sc:{PALETTE[(drag.hue + 2) % PALETTE.length]}">
      <span class="dn">{drag.bad ? 'something else is in the way' : `${drag.slots.length} executor${drag.slots.length > 1 ? 's' : ''}`}</span></div>
  {/if}
  {#each slim ? [] : g.extras as k (k.ctl.id)}
    {#if k.play !== 'none'}
      <button type="button" class="xt" style={area(k)} disabled={!tappable(k.play)} onclick={() => extraTap(k.play)}>
        <span class="m en">{k.ctl.name ?? ''}</span><span class="ef">{extraLabel(k.play)}</span>
      </button>
    {/if}
  {/each}
  {#each boxes as b (b.r.device)}
    <div class="ring" class:idle={!(snap?.input?.ring_on ?? []).includes(b.r.device)} class:drag={ringDrag.active && ringDrag.device === b.r.device}
      style="left:{b.left - 2}px;top:{b.top - 2}px;width:{b.width + 4}px;height:{b.height + 4}px;--rc:{b.r.color}">
      <span class="tag" role="slider" tabindex="-1" aria-label="Move the {b.r.tag} ring" aria-valuenow={b.r.origin} title="{b.r.device}: drag onto other buttons"
        onpointerdown={(ev) => { if (rights.canProgram) dragRing(ev, b.r, grid); }}>{b.r.tag} <span class="gr"><Icon n="grip" /></span></span>
    </div>
  {/each}
</div>

{#if assignAt}
  {@const A = assignAt}
  {@const S = spreadOffer(A.slot)}
  <AssignList at={A.at} title="Assign to {page}.{A.slot}" onclose={() => (assignAt = null)}
    spread={S ? { name: S.name, a: S.a } : null}
    onpick={(a) => engine.send({ cmd: 'edit', op: 'assign', page, slot: A.slot, assignment: a, fader: 'master',
      keys: S && spreadKind(a)?.id === S.id ? S.keys : keysFor(a, undefined) } as never).catch(() => {})} />
{/if}

<style>
  .sv { position: relative; height: 100%; min-height: 0; display: grid; gap: 4px; padding: 3px; box-sizing: border-box; overflow: hidden; }
  .ex { position: relative; min-width: 0; min-height: 0; display: flex; border-top: 3px solid var(--rail); }
  .spread { position: relative; border: 1px solid color-mix(in srgb, var(--sc) 55%, transparent); border-top: 3px solid var(--sc); border-radius: 4px;
    background: color-mix(in srgb, var(--sc) 5%, transparent); pointer-events: none; z-index: 0; box-sizing: border-box; }
  .spread .sn { position: absolute; right: 4px; top: 1px; font: 8px 'JetBrains Mono', ui-monospace, monospace; color: var(--sc); opacity: .8; }
  .ex.inrun { z-index: 1; margin: 0 3px; border-top: 0; }
  /* Inside the spread's frame: clear of its 3 px top and 1 px sides / bottom. */
  .ex.inrun.rfirst { margin-top: 5px; }
  .ex.inrun.rlast { margin-bottom: 3px; }
  .ex.inrun :global(.sk), .ex.inrun :global(.col) { background: transparent; }
  .edge { position: absolute; left: 50%; width: 44px; height: 14px; margin-left: -22px; z-index: 5; cursor: ns-resize; touch-action: none;
    display: flex; align-items: center; justify-content: center; }
  .edge::after { content: ''; width: 28px; height: 4px; border-radius: 2px; background: var(--sel); box-shadow: 0 0 0 1px #000; }
  .edge.top { top: -4px; } .edge.bottom { bottom: -4px; }
  .dragspan { position: relative; z-index: 4; border: 2px dashed var(--sc); border-radius: 4px; margin: -2px; pointer-events: none; background: color-mix(in srgb, var(--sc) 12%, transparent); }
  .dragspan.bad { border-color: #d44; background: rgba(220, 60, 60, .12); }
  .dragspan .dn { position: absolute; left: 50%; bottom: 4px; transform: translateX(-50%); font-size: 11px; background: #111; padding: 1px 6px; border-radius: 2px; color: #eee; white-space: nowrap; }
  .setup { position: absolute; inset: 0; z-index: 3; background: rgba(255, 200, 60, .05); border: 1px dashed var(--sel); border-radius: 4px; cursor: pointer; padding: 0; }
  .setup { touch-action: none; }
  .setup.mvfrom { opacity: .45; }
  .setup.mvto { background: rgba(255, 200, 60, .22); border: 2px solid var(--sel); }
  .mvghost { position: fixed; z-index: 50; pointer-events: none; transform: translate(12px, -50%); padding: 4px 8px; border-radius: 2px;
    background: var(--sel-bg); border: 1px solid var(--sel); color: var(--sel); font-size: 11px; white-space: nowrap; }
  .setup:active { background: rgba(255, 200, 60, .15); }
  .setup.empty { border-color: rgba(255, 200, 60, .35); background: transparent; display: flex; align-items: center; justify-content: center; }
  .setup .pl { font-size: 20px; color: rgba(255, 200, 60, .6); font-weight: 300; }
  /* A fader or knob and its key: one framed tile, so it reads as one executor. */
  .ex.grp { box-shadow: inset 0 0 0 1px rgba(255, 255, 255, .09); border-radius: 4px; padding: 2px; background: rgba(255, 255, 255, .015); box-sizing: border-box; }
  .ex.key :global(.sk) { flex: 1; height: auto; min-height: 0; }
  .ex :global(.col) { min-height: 0; }
  .ex :global(.kd), .ex :global(.kt) { flex: 1; min-width: 0; }
  .xt { min-width: 0; min-height: 0; display: flex; flex-direction: column; align-items: flex-start; justify-content: center; text-align: left; padding: 0 6px;
    background: #171717; border: 1px dashed #333; border-radius: 2px; color: #ddd; overflow: hidden; }
  .xt:disabled { opacity: 1; color: #999; cursor: default; }
  .en { font-size: 8px; color: var(--dim); white-space: nowrap; }
  .ef { font-size: 11px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 100%; }
  .ring { position: absolute; border: 2px solid var(--rc); border-radius: 3px; pointer-events: none; box-sizing: border-box; }
  .ring.idle { border-style: dashed; }
  .ring.drag { box-shadow: 0 0 0 1px var(--rc), 0 0 12px color-mix(in srgb, var(--rc) 45%, transparent); }
  .tag { position: absolute; top: -1px; right: -1px; padding: 0 4px; font: 700 9px/13px 'JetBrains Mono', ui-monospace, monospace; color: #111; background: var(--rc);
    border-radius: 0 2px 0 2px; white-space: nowrap; pointer-events: auto; cursor: grab; touch-action: none; }
  .tag::before { content: ''; position: absolute; inset: -8px 0 -10px -12px; }
  .gr { opacity: .7; }
</style>
