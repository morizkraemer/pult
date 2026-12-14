<script lang="ts">
  // Playbacks window, Display = Labels only: what is on the controller's
  // strips as small labels laid out like the hardware (MA3's executor
  // label bar), for 1-2 grid rows so the rest of the screen stays free for
  // Layouts. Per strip: knob functions with a thin value bar, executor
  // number + name, running cue, key names, fader level as a bar.
  // Tap = select (as the label in Playbacks), drag sideways on the level
  // bar = move the fader.
  import { engine } from '../lib/engine.svelte';
  import { cellsContext, layoutPx } from '../lib/winSize';
  import { ui } from '../lib/ui.svelte';
  import { execKeys, keyLabel, type ExecView } from '../lib/executors';
  import { startDrag } from '../lib/drag';

  import type { StripLabel } from '../lib/stripLabels';
  // bar: the playback bar (64 px): one line of knob and pad chips over the name.
  let { cols, bar = false }: { cols: StripLabel[]; bar?: boolean } = $props();
  const page = $derived(engine.snap?.state.page ?? 1);
  let rawH = $state(0);
  let rawW = $state(0);
  // Layout choices follow grid cells, so they match on every screen (lib/winSize layoutPx).
  const winCells = cellsContext();
  const W = $derived(layoutPx(winCells, rawW, 0).w);
  const H = $derived(layoutPx(winCells, 0, rawH).h);
  // 1 row (~70 px): name, cue, level. 2 rows (~140): + knobs and keys.
  const tall = $derived(H >= 96);
  // One line (under 60 px): number + name on one line, the level fills the cell behind them.
  const one = $derived(H > 0 && H < 60);
  const per = $derived(W / Math.max(1, cols.length));
  function level(e: PointerEvent, x: ExecView) {
    if (!x.exec) return;
    const el = e.currentTarget as HTMLElement;
    const set = (ev: PointerEvent) => {
      const r = el.getBoundingClientRect();
      engine.fire({ cmd: 'fader', page, slot: x.slot, value: Math.max(0, Math.min(1, (ev.clientX - r.left) / r.width)) });
    };
    set(e);
    startDrag(el, e, { move: set });
  }
</script>

<div class="pl" class:bar class:one bind:clientHeight={rawH} bind:clientWidth={rawW}>
  {#each cols as { x, knobs, keys, pads } (x.slot)}
    <div class="c" class:run={x.running} class:empty={!x.exec || x.exec.assignment === 'empty'} class:sel={x.exec && ui.selectedExecutor === x.exec.id}>
      {#if bar && (knobs.length || pads?.length)}
        <div class="chips m">
          {#each knobs as k}<span class="kc"><span class="kl">{k.fn}</span> {k.text(k.value)}<i style="width:{k.value * 100}%"></i></span>{/each}
          {#each pads ?? [] as p (p.slot)}<span class="pc" class:pon={p.exec && p.exec.assignment !== 'empty'} class:prun={p.running}>{p.name || `${page}.${p.slot}`}</span>{/each}
        </div>
      {/if}
      {#if tall && !bar && knobs.length}
        <div class="kn">
          {#each knobs as k}
            <span class="m kf"><span class="kl">{k.fn}</span><span class="kv">{k.text(k.value)}</span><i style="width:{k.value * 100}%"></i></span>
          {/each}
        </div>
      {/if}
      {#if tall && !bar && pads?.length}
        <div class="pd">{#each pads as p (p.slot)}<span class="m" class:prun={p.running} class:pon={p.exec && p.exec.assignment !== 'empty'}>{p.name || `${page}.${p.slot}`}</span>{/each}</div>
      {/if}
      <button type="button" class="lb" onclick={() => { if (x.exec) ui.selectedExecutor = x.exec.id; }}>
        <span class="m num">{page}.{x.slot}</span><span class="nm">{x.name || ' '}</span>
        {#if per > 90 && !one}<span class="cue">{x.info}</span>{/if}
      </button>
      {#if tall && keys}
        <div class="ks m">{#each execKeys(x.exec).slice(0, keys) as k}<span>{x.exec ? keyLabel(k) : ''}</span>{/each}</div>
      {/if}
      <div class="lv" role="slider" tabindex="-1" aria-label="Level {page}.{x.slot}" aria-valuenow={Math.round(x.level * 100)} onpointerdown={(e) => level(e, x)}>
        <i style="width:{x.level * 100}%"></i><span class="m">{Math.round(x.level * 100)}</span>
      </div>
    </div>
  {/each}
</div>
<style>
  .pl { height: 100%; display: flex; gap: 2px; padding: 2px; }
  .c { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; background: #161616; border: 1px solid var(--tile-line); border-radius: 2px; padding: 2px; }
  .c.run { border-top: 2px solid var(--run); }
  .c.sel { border-color: var(--sel-line); background: var(--sel-bg); }
  .c.empty { opacity: .4; }
  .lb { flex: 1; min-height: 0; display: flex; flex-direction: column; align-items: flex-start; text-align: left; background: none; border: 0; padding: 0 3px; color: #e0e0e0; overflow: hidden; }
  .num { font-size: 9px; color: var(--dim); line-height: 1.1; }
  .nm { font-size: 12px; line-height: 1.2; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 100%; }
  .cue { font-size: 10px; color: #9a9a9a; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 100%; }
  .run .cue { color: var(--run); }
  .kn { display: flex; flex-direction: column; gap: 1px; }
  .kf { position: relative; display: flex; justify-content: space-between; font-size: 9px; padding: 1px 3px 3px; background: #101010; border-radius: 2px; }
  .kf .kl { color: #c9b36a; } .kf .kv { color: #e2b93b; }
  .kf i { position: absolute; left: 0; bottom: 0; height: 2px; background: #e2b93b; }
  .run .kf i { background: var(--run); }
  .pd { display: grid; grid-template-columns: repeat(auto-fill, minmax(42px, 1fr)); gap: 1px; font-size: 9px; }
  .pd span { background: #121212; color: #555; border-radius: 2px; padding: 1px 3px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .pd .pon { color: #bbb; background: #1e1e1e; }
  .pd .prun { color: #fff; background: #2d4a32; }
  .chips { display: flex; gap: 2px; font-size: 9px; overflow: hidden; flex: none; }
  .chips span { position: relative; background: #121212; color: #666; border-radius: 2px; padding: 1px 4px 2px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; min-width: 0; flex: 0 1 auto; }
  .chips .kc { color: #e2b93b; flex: none; }
  .chips .kl { color: #c9b36a; }
  .chips .kc i { position: absolute; left: 0; bottom: 0; height: 2px; background: #e2b93b; }
  .chips .pon { color: #bbb; background: #1e1e1e; }
  .chips .prun { color: #fff; background: #2d4a32; }
  .bar { padding: 0; }
  .bar .lv { height: 6px; }
  .bar .lv span { display: none; }
  .ks { display: flex; gap: 2px; font-size: 9px; color: #aaa; }
  .ks span { flex: 1; text-align: center; background: #202020; border-radius: 2px; padding: 1px 0; white-space: nowrap; overflow: hidden; }
  .lv { position: relative; height: 14px; flex: none; background: #0d0d0d; border: 1px solid #262626; border-radius: 2px; touch-action: none; cursor: ew-resize; }
  .lv i { position: absolute; left: 0; top: 0; bottom: 0; background: #4a4a4a; }
  .run .lv i { background: #3f6b45; }
  .lv span { position: absolute; right: 3px; top: 0; font-size: 9px; line-height: 12px; color: #ddd; }
  .one .c { position: relative; padding: 0; justify-content: center; }
  .one .lb { flex-direction: row; align-items: baseline; gap: 5px; position: relative; z-index: 1; padding: 0 6px; flex: none; pointer-events: none; }
  .one .lv { position: absolute; inset: 0; height: auto; border: 0; background: transparent; }
  .one .lv i { opacity: .55; }
  .one .lv span { line-height: 1; top: auto; bottom: 3px; }
</style>
