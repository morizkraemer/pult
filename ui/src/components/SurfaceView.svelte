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
  import { extraLabel, firstSlot, PALETTE, surfaceGrid, type Controller, type ExecKind } from '../lib/controllers';
  import { COMMAND_KEYS, CONTROLLER_KEYS } from '../lib/commandKeys';
  import { dragRing, gridWidth, ringDrag, ringFirst, rings, type ShownRing } from '../lib/ring.svelte';
  import { rights } from '../lib/rights.svelte';
  import { ui } from '../lib/ui.svelte';
  import AssignList from './AssignList.svelte';
  import { keysFor } from '../lib/executors';
  import { openExecutor } from '../lib/executorPopup';
  import ExecutorStrip from './ExecutorStrip.svelte';
  import KnobExec from './KnobExec.svelte';
  import InfoTile from './InfoTile.svelte';
  import StripKey from './StripKey.svelte';

  // narrow: executors under 84 layout px (slim faders, tile knobs); tiny: under 56 (keys drop the name).
  // shape: preview in the Surfaces editor, empty faders still look like faders.
  let { surface, display = 'controls', narrow = false, tiny = false, shape = false }: { surface: Controller; display?: 'controls' | 'labels' | 'info'; narrow?: boolean; tiny?: boolean; shape?: boolean } = $props();

  const snap = $derived(engine.snap);
  const page = $derived(snap?.state.page ?? 1);
  const g = $derived(surfaceGrid(surface));
  let w = $state(0), h = $state(0);
  const views = $derived(new Map(engine.show ? g.execs.map((e) => [e.slot, execView(engine.show!, snap, page, e.slot)]) : []));
  const W: Record<ExecKind, string> = { fader: 'minmax(0, 4fr)', knob: 'minmax(0, 1.6fr)', key: 'minmax(0, 1fr)' };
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
  const rowsCss = $derived(slim ? `repeat(${labelRows.length}, minmax(0, 1fr))` : g.rowKind.map((k) => W[k]).join(' '));
  const colsCss = $derived(`repeat(${g.xs.length}, minmax(0, 1fr))`);
  const area = (r: { row: number; col: number; rows?: number; cols?: number }) =>
    `grid-row:${r.row + 1} / span ${r.rows ?? 1};grid-column:${r.col + 1} / span ${r.cols ?? 1}`;

  // The same sequence on several executors: a rail in one colour on each, so they read as one.
  const rails = $derived.by(() => {
    const count = new Map<number, number>();
    for (const x of views.values()) if (x.sequence != null) count.set(x.sequence, (count.get(x.sequence) ?? 0) + 1);
    return (x: ExecView | undefined) => (x?.sequence != null && (count.get(x.sequence) ?? 0) > 1 ? PALETTE[(x.sequence + 2) % PALETTE.length] : '');
  });

  // Spread: executors stacked in one column that hold the same sequence draw
  // as one tile (one frame and name; the ones under the top show only their
  // key function). Each stays its own executor with its own settings.
  type Run = { col: number; row: number; rows: number; seq: number; slots: number[] };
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
          runs.push({ col: a.col, row: a.row, rows: z.row + z.rows - a.row, seq: views.get(a.slot)!.sequence!, slots: run.map((e) => e.slot) });
          run.forEach((e, i) => { inRun.add(e.slot); if (i) body.add(e.slot); });
        }
        run = [];
      };
      for (const e of list) {
        const seq = views.get(e.slot)?.sequence ?? null;
        const prev = run[run.length - 1];
        if (prev && seq != null && seq === views.get(prev.slot)?.sequence && e.row === prev.row + prev.rows) run.push(e);
        else { flush(); if (seq != null) run = [e]; }
      }
      flush();
    }
    return { runs, body, inRun };
  });
  /** An empty slot right under or over a sequence executor in its column: offer to spread that sequence onto it. */
  function spreadOffer(slot: number): { name: string; seq: number; keys: string[] } | null {
    const e = g.execs.find((x) => x.slot === slot);
    if (!e) return null;
    const near = g.execs.filter((x) => x.col === e.col && x.cols === 1 && (x.row + x.rows === e.row || e.row + e.rows === x.row));
    const n = near.map((x) => views.get(x.slot)).find((v) => v?.sequence != null);
    if (!n) return null;
    const used = g.execs.filter((x) => views.get(x.slot)?.sequence === n.sequence).flatMap((x) => views.get(x.slot)?.exec?.keys ?? []);
    return { name: n.name, seq: n.sequence!, keys: [['go', 'go_back', 'flash', 'pause', 'top', 'off'].find((k) => !used.includes(k as never)) ?? 'toggle'] };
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
  let assignAt = $state<{ slot: number; at: DOMRect } | null>(null);
  const openAssign = (slot: number, at: DOMRect) => { assignAt = { slot, at }; };
</script>

<div class="sv" class:labels={slim} bind:this={el} bind:clientWidth={w} bind:clientHeight={h}
  style="grid-template-columns:{colsCss};grid-template-rows:{rowsCss}">
  {#each spread.runs as r (r.slots[0])}
    <div class="spread" style="{area(r)};--sc:{PALETTE[(r.seq + 2) % PALETTE.length]}"><span class="sn">{page}.{r.slots[0]}–{r.slots[r.slots.length - 1]}</span></div>
  {/each}
  {#each placed as e (e.slot)}
    {@const x = views.get(e.slot)}
    {#if x}
      <div class="ex {e.kind}" class:grp={e.kind !== 'key' && !!e.key && !spread.inRun.has(e.slot)} class:inrun={spread.inRun.has(e.slot)} class:body={spread.body.has(e.slot)} style="{area(e)};--rail:{(!spread.inRun.has(e.slot) && rails(x)) || 'transparent'}" data-bslot={isRing && e.kind === 'key' ? e.slot : undefined}>
        {#if display === 'info'}<InfoTile {x} {page} />
        {:else if display === 'labels'}
          {#if e.kind === 'key'}<StripKey {x} {page} small={tiny} keyOnly={spread.body.has(e.slot)} />
          {:else}<KnobExec {x} {page} look="tile" size="S" noKey={!e.key} fader={e.kind === 'fader'} />{/if}
        {:else if e.kind === 'fader'}<ExecutorStrip {x} {page} keysShown={e.key ? 1 : 0} {narrow} {shape} keyBelow={!!e.key && !!e.main && e.key.y > e.main.y} />
        {:else if e.kind === 'knob'}<KnobExec {x} {page} look={narrow ? 'tile' : 'dial'} size={narrow ? 'S' : 'M'} noKey={!e.key} />
        {:else}<StripKey {x} {page} small={tiny} keyOnly={spread.body.has(e.slot)} />{/if}
        {#if ui.execSetup && !shape}
          <!-- Setup mode (gear in the title bar): a tap opens this executor's settings. -->
          <button type="button" class="setup" class:empty={!x.exec} aria-label="{x.exec ? 'Settings of' : 'Assign to'} executor {page}.{e.slot}"
            onclick={(ev) => (x.exec ? openExecutor(x.exec.id) : openAssign(e.slot, ev.currentTarget.getBoundingClientRect()))}>{#if !x.exec}<span class="pl">+</span>{/if}</button>
        {/if}
      </div>
    {/if}
  {/each}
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
        onpointerdown={(ev) => { if (rights.canProgram) dragRing(ev, b.r, grid); }}>{b.r.tag} <span class="gr">⠿</span></span>
    </div>
  {/each}
</div>

{#if assignAt}
  {@const A = assignAt}
  {@const S = spreadOffer(A.slot)}
  <AssignList at={A.at} title="Assign to {page}.{A.slot}" onclose={() => (assignAt = null)}
    spread={S ? { name: S.name, a: { sequence: S.seq } } : null}
    onpick={(a) => engine.send({ cmd: 'edit', op: 'assign', page, slot: A.slot, assignment: a, fader: 'master',
      keys: S && typeof a === 'object' && 'sequence' in a && a.sequence === S.seq ? S.keys : keysFor(a, undefined) } as never).catch(() => {})} />
{/if}

<style>
  .sv { position: relative; height: 100%; min-height: 0; display: grid; gap: 4px; padding: 3px; box-sizing: border-box; overflow: hidden; }
  .ex { position: relative; min-width: 0; min-height: 0; display: flex; border-top: 3px solid var(--rail); }
  .spread { position: relative; border: 1px solid color-mix(in srgb, var(--sc) 55%, transparent); border-top: 3px solid var(--sc); border-radius: 4px;
    background: color-mix(in srgb, var(--sc) 5%, transparent); margin: -2px; pointer-events: none; z-index: 0; }
  .spread .sn { position: absolute; right: 4px; top: 1px; font: 8px 'JetBrains Mono', ui-monospace, monospace; color: var(--sc); opacity: .8; }
  .ex.body :global(.name), .ex.body :global(.inf), .ex.body :global(.info), .ex.body :global(.nmr) { visibility: hidden; }
  .ex.inrun { z-index: 1; margin: 0 3px; border-top: 0; }
  .ex.inrun :global(.sk), .ex.inrun :global(.col) { background: transparent; }
  .setup { position: absolute; inset: 0; z-index: 3; background: rgba(255, 200, 60, .05); border: 1px dashed var(--sel); border-radius: 4px; cursor: pointer; padding: 0; }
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
