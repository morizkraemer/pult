<script lang="ts">
  // Running playbacks (board 13 / 13B, MA3 "Running Playbacks"): every
  // running sequence on any page, so a cue list left running on page 1 can
  // be found and stopped from page 3. Macros running on this screen are
  // listed too. Large: All / This page / Other pages, cue → next, level,
  // Go+ and Off. Medium: executor, name, Off. Small: counts and chips (a chip tap goes to
  // the executor's page, never Off: too easy to hit by mistake).
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { runningRows, type RunningRow } from '../lib/executors';

  let W = $state(0);
  let H = $state(0);
  const size = $derived(W === 0 ? 'l' : W < 260 || H < 120 ? 's' : W < 460 || H < 200 ? 'm' : 'l');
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
</script>

<div class="rp sz-{size}" bind:clientWidth={W} bind:clientHeight={H}>
  {#if size === 's'}
    <div class="cnt"><span class="m">{rows.length}</span> running{#if rows.length !== here}<span class="dim"> · {here} here</span>{/if}{#if macros.length}<span class="dim"> · {macros.length} macro{macros.length === 1 ? '' : 's'}</span>{/if}</div>
    <div class="chips">
      {#each rows as r (r.sequence)}
        <button type="button" class="tile chip" class:other={!r.here} onclick={() => jump(r)} aria-label="{r.name}: go to page {r.page}">{r.exec ?? '–'} {r.name}</button>
      {/each}
      {#each macros as m (m.id)}<span class="tile chip mac">{m.name}</span>{/each}
    </div>
  {:else}
    {#if size === 'l'}
      <div class="bar">
        {#each [['all', `All ${rows.length}`], ['here', `This page ${here}`], ['other', `Other pages ${rows.length - here}`]] as [k, l]}
          <button type="button" class="tile c f" class:on={filter === k} onclick={() => (filter = k as typeof filter)}>{l}</button>
        {/each}
        <span style="flex:1"></span>
        <button type="button" class="tile c f red" disabled={!shown.length} onclick={offAll}>Off {filter === 'all' ? 'all' : 'these'}</button>
      </div>
    {/if}
    <div class="list">
      {#each shown as r (r.sequence)}
        {@const pb = r.playback}
        <div class="row" class:other={!r.here}>
          <button type="button" class="tile c ex m" disabled={r.page == null} onclick={() => jump(r)} title="Go to page {r.page}">{r.exec ?? '–'}</button>
          <span class="nm"><span>{r.name}</span>
            {#if size === 'l'}<span class="dim cue m">{pb.cue_number}{pb.cue_name ? ' ' + pb.cue_name : ''}{#if pb.next_cue_number != null} → {pb.next_cue_number}{/if}{pb.paused ? ' · paused' : ''}</span>{/if}
          </span>
          {#if size === 'l'}
            <span class="lvl"><span class="fill" style="width:{pct(r.level)}"></span><span class="m v">{pct(r.level)}</span></span>
            <button type="button" class="tile c k" onclick={() => go(r)}>Go+</button>
          {/if}
          <button type="button" class="tile c k red" onclick={() => off(r)}>Off</button>
        </div>
      {/each}
      {#each macros as m (m.id)}
        <div class="row mac">
          <span class="tile c ex m">M{m.id}</span>
          <span class="nm"><span>{m.name}</span>{#if size === 'l'}<span class="dim cue">macro on this screen</span>{/if}</span>
          <button type="button" class="tile c k red" onclick={() => ui.stopMacro(m.id)}>Stop</button>
        </div>
      {/each}
      {#if !shown.length && !macros.length}<p class="dim empty">Nothing running{filter !== 'all' && rows.length ? ' here' : ''}.</p>{/if}
    </div>
  {/if}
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
  .empty { margin: 6px 4px; }
  .cnt { padding: 4px 6px; flex: none; }
  .chips { display: flex; flex-wrap: wrap; gap: 2px; padding: 0 3px 3px; overflow: hidden; }
  .chip { height: 26px; padding: 0 6px; font-size: 10px; border-color: #2f4f2f; color: var(--run); max-width: 100%; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .chip.other { opacity: .7; }
  .chip.mac { color: #b8a8f0; border-color: #4a3f70; }
</style>
