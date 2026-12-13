<script lang="ts" module>
  let saved: { x: number; y: number } | null = null;
</script>

<script lang="ts">
  // The line editor pop-up for one cue line (boards 17A/17B): MA3's recipe
  // line cells. Selection and Values take a pool tile tap (Groups, Presets
  // incl. phaser presets, a fixture in the Layout view) or a typed number; MAtricks and
  // fade / delay fans apply live over the target's current fixtures
  // (pult-core recipe.rs). Not modal: the pools stay usable while it is open.
  // `compact` (medium / small Cue sheet) splits it into three tabs.
  import { onDestroy, untrack } from 'svelte';
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { isOff, isRecipe, lineFan, targetFixtures } from '../lib/recipe';
  import { linePhaser } from '../lib/phaser';
  import { cellChoices, withCell } from '../lib/lineCells';
  import Dropdown from './Dropdown.svelte';
  import { toMatricks, type CueLine, type FixtureId, type LineMatricks, type MatricksAxis, type Show } from '../lib/types';

  let { show, sequence, number, index, line, count, compact = false, fresh = false, label, onclose, onnav }: {
    show: Show; sequence: number; number: number; index: number; line: CueLine; count: number;
    /** A new empty line: open on Ingredients with Selection armed. */
    fresh?: boolean;
    compact?: boolean; label: (l: CueLine, part: 'target' | 'content') => string;
    onclose: () => void; onnav: (to: number) => void;
  } = $props();

  // Drag the header to move the pop-up off the pool you need; it stays there
  // for the next line.
  let pos = $state<{ x: number; y: number } | null>(saved);
  function drag(e: PointerEvent) {
    if ((e.target as HTMLElement).closest('button')) return;
    const box = (e.currentTarget as HTMLElement).parentElement!.getBoundingClientRect();
    const dx = e.clientX - box.left, dy = e.clientY - box.top;
    const move = (m: PointerEvent) => {
      pos = { x: Math.max(0, Math.min(innerWidth - 120, m.clientX - dx)), y: Math.max(0, Math.min(innerHeight - 40, m.clientY - dy)) };
      saved = pos;
    };
    const up = () => { removeEventListener('pointermove', move); removeEventListener('pointerup', up); };
    addEventListener('pointermove', move);
    addEventListener('pointerup', up);
  }

  type Box = 'sel' | 'val' | 'mx';
  /** Opened on a new empty line (read once, at open). */
  const isFresh = untrack(() => fresh);
  let armed = $state<Box | null>(null);
  let typed = $state('');
  let tab = $state<'ing' | 'mx' | 'fan'>(isFresh ? 'ing' : 'mx');

  const put = async (l: CueLine) => {
    try { await engine.send({ cmd: 'edit', op: 'put_cue_line', sequence, number, index, line: l } as never); }
    catch (e) { ui.echo = { text: (e as Error).message, error: true }; }
  };
  const withMx = (m: LineMatricks): CueLine => {
    const l: CueLine = { ...line };
    if (isOff(m)) delete l.matricks; else l.matricks = m;
    return l;
  };

  // ---- ingredients
  const takeWords = (box: Box, words: string): CueLine | null => withCell(show, line, box, words);
  /** Where the armed box's dropdown hangs (Moriz 13 Dec: pick from a dropdown; pool tiles still work). */
  let ddAt = $state<DOMRect | null>(null);
  let ddFilter = $state('');
  function arm(box: Box, el?: HTMLElement) {
    if (armed === box) return disarm();
    ddFilter = '';
    ddAt = el?.getBoundingClientRect() ?? document.querySelector<HTMLElement>(`.pop button.ing[data-box="${box}"]`)?.getBoundingClientRect() ?? null;
    armed = box;
    typed = '';
    const what = { sel: 'Selection', val: 'Values', mx: 'MAtricks' }[box];
    ui.echo = { text: box === 'sel' ? 'Tap a group or a fixture for the selection, or type it' : box === 'val' ? 'Tap a preset (a phaser preset too) for the values, or type it' : 'Tap a MAtricks pool object the line follows, or type it', error: false };
    ui.pick = {
      label: box === 'sel' ? 'Selection: tap a group or a fixture' : box === 'val' ? 'Values: tap a preset' : 'MAtricks: tap a MAtricks pool object',
      take: (words) => {
        const l = takeWords(box, words);
        if (!l) return false;
        put(l);
        ui.echo = { text: `${what}: ${words}`, error: false };
        disarm();
        if (isFresh && box === 'sel' && 'values' in line.content && !Object.keys(line.content.values).length) arm('val');
        return true;
      },
    };
  }
  /** What the armed box can take, filtered by what is typed. */
  const choices = $derived(armed ? cellChoices(show, line, armed, ddFilter) : []);
  function choose(words: string) {
    if (!armed) return;
    const box = armed;
    const l = takeWords(box, words);
    if (!l) return;
    put(l);
    disarm();
    if (isFresh && box === 'sel' && 'values' in line.content && !Object.keys(line.content.values).length) arm('val');
  }
  function disarm() { armed = null; ddAt = null; if (ui.pick) ui.pick = null; }
  function enter() {
    if (!armed) return;
    const l = takeWords(armed, typed);
    if (!l) { ui.echo = { text: armed === 'sel' ? 'type a group number (8) or Fixture 101' : armed === 'val' ? 'type a preset (4.2)' : 'type a MAtricks pool number (20)', error: true }; return; }
    put(l);
    disarm();
  }
  // Selection from the programmer: its one group, else its fixtures.
  function useSelection() {
    const p = engine.snap?.state.programmer;
    if (!p?.selection.length) { ui.echo = { text: 'nothing selected', error: true }; return; }
    const groups = (p.sources ?? []).filter((s) => 'group' in s);
    const target = groups.length === 1 && p.sources?.length === 1 ? { group: (groups[0] as { group: number }).group } : { fixtures: [...p.selection] as FixtureId[] };
    put({ ...line, target });
    disarm();
  }
  onDestroy(disarm);
  // A new empty line: Selection is armed, then Values (MA3 recipe: pick the ingredients in turn).
  if (isFresh) queueMicrotask(() => arm('sel'));

  // ---- MAtricks and fans
  const mx = $derived<LineMatricks>(line.matricks ?? {});
  // The line's MAtricks run along X (its target in order).
  const ax = $derived(toMatricks(mx).x);
  const withX = (a: Partial<MatricksAxis>): LineMatricks => { const m = toMatricks(mx); return { ...m, align: 'off', x: { ...m.x, ...a }, fade: mx.fade, delay: mx.delay }; };
  const level = (k: 'block' | 'group' | 'wings') => (ax[k] > 1 ? ax[k] : 0);
  function step(k: 'block' | 'group' | 'wings', d: 1 | -1) {
    const v = level(k);
    const n = d > 0 ? (v < 2 ? 2 : v + 1) : v <= 2 ? 0 : v - 1;
    put(withMx(withX({ [k]: n })));
  }
  const shuffle = () => put(withMx(withX({ shuffle: ax.shuffle ? 0 : 1 + Math.floor(Math.random() * 9999) })));
  const tm = (v: number) => Math.round(Math.max(0, Math.min(600, v)) * 100) / 100;
  function fan(k: 'fade' | 'delay', end: 0 | 1, d: number | null, set?: number) {
    const r: [number, number] = [...(mx[k] ?? [0, 0])] as [number, number];
    r[end] = tm(set ?? r[end] + (d ?? 0));
    const m = { ...mx, [k]: r };
    if (r[0] === 0 && r[1] === 0) delete m[k];
    put(withMx(m));
  }
  let editing = $state<string | null>(null);
  const focus = (el: HTMLInputElement) => { el.focus(); el.select(); };
  function typedFan(k: 'fade' | 'delay', end: 0 | 1, raw: string) {
    editing = null;
    const v = parseFloat(raw);
    if (v >= 0) fan(k, end, null, v);
  }

  const rows = $derived(lineFan(show, line));
  const showing = $derived(mx.delay ? 'delay' : mx.fade ? 'fade' : null);
  const count8 = $derived(compact ? 8 : 12);
  const fixtures = $derived(targetFixtures(show, line).length);
</script>

{#snippet stepper(name: string, value: string, on: boolean, down: () => void, up: () => void, key?: string, raw?: number, set?: (v: string) => void)}
  <div class="stp" class:on>
    <button type="button" aria-label="{name} down" onclick={down}>−</button>
    {#if key && editing === key && set}
      <label class="v">{name}<input use:focus class="m" inputmode="decimal" value={raw ?? 0}
        onkeydown={(e) => { if (e.key === 'Enter') set(e.currentTarget.value); if (e.key === 'Escape') editing = null; }}
        onblur={(e) => editing === key && set(e.currentTarget.value)} /></label>
    {:else}
      <button type="button" class="v" disabled={!key} onclick={() => key && (editing = key)}>{name}<b>{value}</b></button>
    {/if}
    <button type="button" aria-label="{name} up" onclick={up}>+</button>
  </div>
{/snippet}

{#snippet ingredients()}
  <div class="sec">Ingredients · tap a box, then a pool tile, or type</div>
  <div class="ings">
    <button type="button" class="ing" data-box="sel" class:ed={armed === 'sel'} onclick={(e) => arm('sel', e.currentTarget)}><span class="n">Selection</span><span class="nm">{label(line, 'target')}{'group' in line.target ? ` · ${fixtures}` : ''}</span></button>
    <button type="button" class="ing" data-box="val" class:ed={armed === 'val'} class:phz={!!linePhaser(show, line)} onclick={(e) => arm('val', e.currentTarget)}><span class="n">Values</span><span class="nm">{label(line, 'content')}</span></button>
    <button type="button" class="ing" data-box="mx" class:ed={armed === 'mx'} onclick={(e) => arm('mx', e.currentTarget)}><span class="n">MAtricks</span><span class="nm">{line.matricks_pool !== undefined ? `MAtricks ${line.matricks_pool} ${(show.matricks ?? []).find((x) => x.id === line.matricks_pool)?.name ?? ''}` : '–'}</span></button>
  </div>
  {#if armed}
    <div class="typed">
      <input class="m" placeholder={armed === 'sel' ? 'Group number, or Fixture 101' : armed === 'val' ? 'Preset 4.2' : 'MAtricks 20'} bind:value={typed} onkeydown={(e) => e.key === 'Enter' && enter()} />
      <button type="button" class="tile c" onclick={enter}>Set</button>
      {#if armed === 'mx' && line.matricks_pool !== undefined}<button type="button" class="tile c" onclick={() => { const l = { ...line }; delete l.matricks_pool; put(l); disarm(); }}>None</button>{/if}
      {#if armed === 'sel'}<button type="button" class="tile c" onclick={useSelection}>Use selection</button>{/if}
    </div>
  {/if}
{/snippet}

{#snippet matricks(cols: number)}
  <div class="sec">MAtricks on this line</div>
  <div class="g" style="grid-template-columns:repeat({cols},minmax(0,1fr))">
    {@render stepper('Blocks', level('block') ? String(level('block')) : 'off', !!level('block'), () => step('block', -1), () => step('block', 1))}
    {@render stepper('Groups', level('group') ? String(level('group')) : 'off', !!level('group'), () => step('group', -1), () => step('group', 1))}
    {@render stepper('Wings', level('wings') ? String(level('wings')) : 'off', !!level('wings'), () => step('wings', -1), () => step('wings', 1))}
    {@render stepper('Shuffle', ax.shuffle ? 'on' : 'off', !!ax.shuffle, shuffle, shuffle)}
  </div>
{/snippet}

{#snippet fans(cols: number)}
  <div class="sec">Fade / delay fan across the selection (seconds)</div>
  <div class="g" style="grid-template-columns:repeat({cols},minmax(0,1fr))">
    {#each [['fade', 0, 'Fade from'], ['fade', 1, 'Fade to'], ['delay', 0, 'Delay from'], ['delay', 1, 'Delay to']] as const as [k, end, name] (name)}
      {@render stepper(name, mx[k] ? String(mx[k]![end]) : '–', !!mx[k] && mx[k]![end] > 0, () => fan(k, end, -0.5), () => fan(k, end, 0.5), `${k}${end}`, mx[k]?.[end], (v) => typedFan(k, end, v))}
    {/each}
  </div>
{/snippet}

{#snippet result()}
  <div class="sec">Result now · {fixtures} fixture{fixtures === 1 ? '' : 's'}{showing ? ` · ${showing}` : ''}</div>
  <div class="res">
    {#each rows.slice(0, count8) as r (r.fixture)}
      <div class="fx"><span>{r.fixture}</span><b>{showing === 'delay' ? (r.delay ?? '–') : showing === 'fade' ? (r.fade ?? '–') : `${Math.round(r.pos * 100)}%`}</b></div>
    {/each}
    {#if rows.length > count8}<div class="fx more">+{rows.length - count8}</div>{/if}
    {#if !rows.length}<span class="dim">no fixtures</span>{/if}
  </div>
{/snippet}

<div class="pop" class:compact class:moved={!!pos} style={pos ? `left:${pos.x}px;top:${pos.y}px` : ''} role="dialog" aria-label="Edit line {index + 1} of cue {number}">
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="ph" onpointerdown={drag}>
    <b>Line {index + 1} · Cue {number}</b>{#if !compact}<span class="dim">recipe line</span>{/if}
    <span style="flex:1"></span>
    <button type="button" class="tb" disabled={index <= 0} onclick={() => onnav(index - 1)}>{compact || index <= 0 ? '◀' : `◀ Line ${index}`}</button>
    <button type="button" class="tb" disabled={index >= count - 1} onclick={() => onnav(index + 1)}>{compact || index >= count - 1 ? '▶' : `Line ${index + 2} ▶`}</button>
    <button type="button" class="tile c x" aria-label="Close" onclick={onclose}>✕</button>
  </div>
  {#if compact}
    <div class="tabs" role="tablist">
      <button type="button" role="tab" class="tab" class:on={tab === 'ing'} aria-selected={tab === 'ing'} onclick={() => (tab = 'ing')}>Ingredients</button>
      <button type="button" role="tab" class="tab" class:on={tab === 'mx'} aria-selected={tab === 'mx'} onclick={() => (tab = 'mx')}>MAtricks</button>
      <button type="button" role="tab" class="tab" class:on={tab === 'fan'} aria-selected={tab === 'fan'} onclick={() => (tab = 'fan')}>Fade / delay</button>
    </div>
    <div class="body panel">
      {#if tab === 'ing'}{@render ingredients()}{:else if tab === 'mx'}{@render matricks(2)}{:else}{@render fans(2)}{/if}
      {@render result()}
    </div>
  {:else}
    <div class="body">
      {@render ingredients()}
      {@render matricks(4)}
      {@render fans(4)}
      {@render result()}
    </div>
  {/if}
  <div class="foot">
    {#if !compact}<span class="dim hint">Live: add a fixture to the group and it takes its place in the fan.</span>{/if}
    <button type="button" class="tile c" disabled={!line.matricks} onclick={() => put(withMx({}))}>Clear{compact ? '' : ' MAtricks'}</button>
    <button type="button" class="tile c" disabled={!isRecipe(line)} title="Freeze this line into fixed values (MA3 Cook)" onclick={async () => {
      try { await engine.send({ cmd: 'edit', op: 'cook', sequence, number, line: index } as never); onclose(); } catch (e) { ui.echo = { text: (e as Error).message, error: true }; }
    }}>Cook line</button>
    <button type="button" class="tile c sel" onclick={onclose}>Done</button>
  </div>
</div>

<svelte:window onkeydown={(e) => { if (e.key === 'Escape' && !editing) { if (armed) disarm(); else onclose(); } }} />

{#if armed && ddAt}
  <Dropdown at={ddAt} title={{ sel: 'Selection', val: 'Values', mx: 'MAtricks' }[armed]} bind:filter={ddFilter} {choices}
    none={armed === 'mx' && line.matricks_pool !== undefined}
    onpick={(w) => { if (w === null) { const l = { ...line }; delete l.matricks_pool; put(l); disarm(); } else choose(w); }}
    onclose={() => (ddAt = null)} />
{/if}

<style>
  .pop { position: fixed; left: 50%; top: 44px; transform: translateX(-50%); z-index: 60; width: min(640px, 96vw); max-height: calc(100vh - 160px);
    background: #171717; border: 1px solid #444; box-shadow: 0 12px 40px rgba(0, 0, 0, .7); display: flex; flex-direction: column; font-size: 12px; }
  .pop.compact { width: min(440px, 96vw); }
  .pop.moved { transform: none; }
  .ph { cursor: move; touch-action: none; }
  .ph { height: 34px; flex: none; display: flex; align-items: center; gap: 8px; padding: 0 4px 0 12px; background: #202020; border-bottom: 1px solid #333; white-space: nowrap; }
  .ph b { color: #e0e0e0; }
  .x { width: 34px; height: 28px; flex: none; }
  .tb { height: 20px; padding: 0 7px; border: 1px solid #3a3a3a; background: #262626; color: #d6d6d6; border-radius: 2px; font-size: 10px; flex: none; }
  .tb:disabled { opacity: .35; }
  .tabs { display: flex; gap: 2px; padding: 3px 3px 0; flex: none; }
  .tab { flex: 1; min-width: 0; height: 30px; border: 1px solid var(--tile-line); border-bottom: 0; background: #151515; color: var(--dim); font-size: 11px; border-radius: 2px 2px 0 0; }
  .tab.on { background: #1c1c1c; color: var(--sel); border-color: #4a4a4a; }
  .body { display: flex; flex-direction: column; gap: 6px; padding: 10px; min-height: 0; }
  .panel { background: #1c1c1c; border-top: 1px solid #4a4a4a; margin: 0 3px; padding: 8px; }
  .sec { font-size: 10px; color: var(--dim); text-transform: uppercase; letter-spacing: .06em; margin-top: 2px; }
  .ings { display: flex; gap: 6px; }
  .ing { flex: 1; min-width: 0; height: 52px; border: 1px solid var(--tile-line); background: var(--tile); border-radius: 2px; text-align: left; padding: 4px 8px;
    display: flex; flex-direction: column; justify-content: space-between; color: var(--text); }
  .ing .n { font-size: 9px; color: var(--dim); text-transform: uppercase; letter-spacing: .06em; }
  .ing.ed { border-color: var(--sel-line); background: var(--sel-bg); color: var(--sel); }
  .ing.phz .nm { color: var(--phaser); }
  .nm { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .typed { display: flex; gap: 4px; }
  .typed input { flex: 1; min-width: 0; height: 32px; background: #0f0f0f; border: 1px solid #444; color: var(--bright); padding: 0 6px; font: inherit; }
  .typed .tile { width: 96px; height: 32px; }
  .g { display: grid; gap: 6px; }
  .stp { display: flex; align-items: stretch; border: 1px solid var(--tile-line); border-radius: 2px; background: var(--tile); height: 44px; box-sizing: border-box; min-width: 0; }
  .stp > button:first-child, .stp > button:last-child { width: 40px; border: 0; background: #222; color: var(--text); font-size: 16px; flex: none; }
  .stp .v { flex: 1; min-width: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; font-size: 10px; color: var(--dim);
    border: 0; background: transparent; white-space: nowrap; overflow: hidden; }
  .stp .v b { font-family: var(--mono); font-size: 14px; color: var(--bright); font-weight: 500; }
  .stp .v input { width: 60px; height: 20px; background: #0f0f0f; border: 1px solid #444; color: var(--bright); text-align: center; font: inherit; }
  .stp.on { border-color: var(--sel-line); background: var(--sel-bg); }
  .stp.on .v b { color: var(--sel); }
  .res { display: flex; gap: 3px; }
  .fx { flex: 1; min-width: 0; height: 40px; border: 1px solid #2e2e2e; background: #161616; border-radius: 2px; display: flex; flex-direction: column;
    align-items: center; justify-content: center; gap: 2px; font-size: 9px; color: var(--dim); overflow: hidden; }
  .fx b { font-family: var(--mono); font-size: 12px; font-weight: 500; color: var(--sel); }
  .fx.more { font-size: 11px; }
  .foot { display: flex; gap: 6px; align-items: center; padding: 8px 10px 10px; flex: none; }
  .foot .tile { width: 110px; height: 36px; }
  .compact .foot .tile { flex: 1; width: auto; }
  .foot .tile:disabled { opacity: .35; }
  .hint { flex: 1; font-size: 11px; }
</style>
