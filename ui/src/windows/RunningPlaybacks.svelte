<script lang="ts">
  import Icon from '../components/Icon.svelte';
  // Running playbacks (board 13 / 13B, MA3 "Running Playbacks"): every
  // running sequence on any page, so a cue list left running on page 1 can
  // be found and stopped from page 3. Macros running on this screen are
  // listed too. Always a list, one row per playback (Moriz, 10 Dec: the old
  // small-size chips wrapped into a mess). Columns drop out as the window
  // narrows: large = page filter bar, executor, name + cue, level, Go+, Off;
  // medium = executor, name + cue, Go+, Off; narrow = executor, name + cue,
  // Off, with a count line on top. Short windows use one-line rows.
  // The executor button jumps to the playback's page.
  import { engine } from '../lib/engine.svelte';
  import { cellsContext, layoutPx } from '../lib/winSize';
  import { ui } from '../lib/ui.svelte';
  import { runningRows, type RunningRow } from '../lib/executors';
  import { cueNum } from '../lib/execDisplay';

  let rawW = $state(0);
  let rawH = $state(0);
  // Layout choices follow grid cells, so they match on every screen (lib/winSize layoutPx).
  const winCells = cellsContext();
  const W = $derived(layoutPx(winCells, rawW, 0).w);
  const H = $derived(layoutPx(winCells, 0, rawH).h);
  const size = $derived(W === 0 ? 'l' : W < 260 ? 's' : W < 460 || H < 200 ? 'm' : 'l');
  const tight = $derived(H > 0 && H < 120);
  let filter = $state<'all' | 'here' | 'other'>('all');

  const rows = $derived(runningRows(engine.show, engine.snap));
  const shown = $derived(size !== 'l' || filter === 'all' ? rows : rows.filter((r) => (filter === 'here') === r.here));
  const here = $derived(rows.filter((r) => r.here).length);
  const macros = $derived(ui.runningMacros.map((id) => ({ id, name: ui.macros.find((m) => m.id === id)?.name || `Macro ${id}` })));

  const off = (r: RunningRow) => engine.fire({ cmd: 'off', sequence: r.sequence });
  const go = (r: RunningRow) => engine.fire({ cmd: 'go', sequence: r.sequence });
  const jump = (r: RunningRow) => { if (r.page != null) engine.fire({ cmd: 'page', page: r.page }); };
  function offAll() { for (const r of shown) off(r); }
  const pct = (v: number) => `${Math.round(v * 100)}%`;
  const cueText = (r: RunningRow) => {
    const pb = r.playback;
    return `${cueNum(pb.cue_number)}${pb.cue_name ? ' ' + pb.cue_name : ''}${pb.next_cue_number != null ? ' → ' + cueNum(pb.next_cue_number) : ''}${pb.paused ? ' · paused' : ''}`;
  };
</script>

<div class="rp sz-{size}" class:tight bind:clientWidth={rawW} bind:clientHeight={rawH}>
  {#if size === 'l'}
    <div class="bar">
      {#each [['all', `All ${rows.length}`], ['here', `This page ${here}`], ['other', `Other pages ${rows.length - here}`]] as [k, l]}
        <button type="button" class="tile c f" class:on={filter === k} onclick={() => (filter = k as typeof filter)}>{l}</button>
      {/each}
      <span style="flex:1"></span>
      <button type="button" class="tile c f red" disabled={!shown.length} onclick={offAll}>Off {filter === 'all' ? 'all' : 'these'}</button>
    </div>
  {:else if !tight}
    <div class="cnt"><span class="m">{rows.length}</span> running{#if rows.length !== here}<span class="dim">&nbsp;· {here} on this page</span>{/if}</div>
  {/if}
  <div class="list">
    {#each shown as r (r.sequence)}
      <div class="row" class:other={!r.here}>
        <button type="button" class="tile c ex m" disabled={r.page == null} onclick={() => jump(r)} title="Go to page {r.page}">{r.exec ?? '–'}</button>
        <span class="nm"><span>{r.name}</span>
          {#if !tight}<span class="dim cue m">{cueText(r)}</span>{/if}
        </span>
        {#if size === 'l'}
          <span class="lvl"><span class="fill" style="width:{pct(r.level)}"></span><span class="m v">{pct(r.level)}</span></span>
        {/if}
        {#if size !== 's'}<button type="button" class="tile c k" onclick={() => go(r)}><span class="iw"><Icon n="running" /> Go+</span></button>{/if}
        <button type="button" class="tile c k red" onclick={() => off(r)}><span class="iw"><Icon n="stop" /> Off</span></button>
      </div>
    {/each}
    {#each macros as m (m.id)}
      <div class="row mac">
        <span class="tile c ex m">M{m.id}</span>
        <span class="nm"><span>{m.name}</span>{#if !tight}<span class="dim cue">macro on this screen</span>{/if}</span>
        <button type="button" class="tile c k red" onclick={() => ui.stopMacro(m.id)}><span class="iw"><Icon n="stop" /> Stop</span></button>
      </div>
    {/each}
    {#if !shown.length && !macros.length}<p class="dim empty">Nothing running{filter !== 'all' && rows.length ? ' here' : ''}.</p>{/if}
  </div>
</div>

<style>
  .rp { height: 100%; display: flex; flex-direction: column; min-height: 0; font-size: 12px; }
  .bar { display: flex; gap: 2px; padding: 3px; flex: none; }
  .f { height: 30px; padding: 0 8px; font-size: 11px; }
  .f.on { border-color: var(--sel-line); color: var(--sel); background: var(--sel-bg); }
  .red { color: var(--warn); border-color: #4a2626; }
  .list { flex: 1; overflow: auto; display: flex; flex-direction: column; gap: 2px; padding: 3px; }
  .row { display: flex; align-items: center; gap: 4px; min-height: 40px; border-left: 3px solid var(--run); background: #161616; padding-left: 3px; }
  .row.other { border-left-color: #3a5a3a; }
  .row.mac { border-left-color: #7a6ab0; }
  .ex { width: 46px; height: 34px; font-size: 11px; flex: none; }
  .ex:disabled { opacity: 1; }
  .nm { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .nm > span { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .cue { font-size: 10px; }
  .lvl { position: relative; width: 70px; height: 16px; flex: none; background: #0f0f0f; border: 1px solid #2a2a2a; }
  .lvl .fill { position: absolute; inset: 0 auto 0 0; background: #2f4f2f; }
  .lvl .v { position: relative; font-size: 10px; padding-left: 4px; }
  .k { width: 52px; height: 34px; flex: none; font-size: 11px; }
  .sz-m .k { width: 44px; }
  .sz-s .ex { width: 40px; }
  .sz-s .k { width: 40px; }
  .tight .row { min-height: 28px; }
  .tight .ex, .tight .k { height: 26px; }
  .empty { margin: 6px 4px; }
  .cnt { padding: 4px 6px 0; flex: none; }
</style>
