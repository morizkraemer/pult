<script lang="ts">
  // PROTOTYPE (console builder mockups): a Console window draws a console
  // layout built in Menu > Console builder, usually shaped like a
  // controller: blocks of knobs, faders, pads and keys on a grid. Each
  // control plays an executor of the current page (knob / fader = the
  // executor's fader function, key / pad = its key), so the screen shows
  // what the hardware does and works on its own by touch.
  import { engine } from '../lib/engine.svelte';
  import { execView, keyLabel, execKeys, type ExecView } from '../lib/executors';
  import KnobExec from '../components/KnobExec.svelte';
  import ExecutorStrip from '../components/ExecutorStrip.svelte';
  import { CONSOLES, type Block } from '../lib/consoles';
  import type { WindowSettings } from '../lib/layout';

  let { settings = {} }: { settings?: WindowSettings } = $props();
  const con = $derived(CONSOLES.find((c) => c.id === settings.console) ?? CONSOLES[0]);
  const snap = $derived(engine.snap);
  const page = $derived(snap?.state.page ?? 1);
  const online = $derived(!!con.device && (snap?.input?.devices ?? []).some((d: { name: string }) => d.name?.toLowerCase().includes(con.device!.toLowerCase())));
  let W = $state(0);
  let H = $state(0);
  // One grid unit; the console keeps its shape and scales to the window.
  // Grid units stretch to fill the window, but never more than 1.5 times
  // wider than tall (or the other way round), so the console keeps its shape.
  const fx = $derived(Math.max(6, (W - 8) / con.cols));
  const fy = $derived(Math.max(6, (H - 8) / con.rows));
  const ux = $derived(Math.min(fx, fy * 1.5));
  const uy = $derived(Math.min(fy, fx * 1.5));
  // Size of one control in a block, in px: L names and readouts, M short, S numbers only.
  const sizeOf = (b: Block) => {
    const n = b.cols ?? b.count ?? 1;
    const w = (b.w * ux) / n, h = (b.h * uy) / (b.rows ?? 1);
    return w < 44 || h < 40 ? 'S' : w < 80 ? 'M' : 'L';
  };
  const views = (b: Block): ExecView[] => {
    const show = engine.show;
    if (!show) return [];
    const n = (b.cols ?? b.count ?? 1) * (b.rows ?? 1);
    return Array.from({ length: n }, (_, i) => {
      const r = Math.floor(i / (b.cols ?? n)), c = i % (b.cols ?? n);
      return execView(show, snap, page, b.first + r * (b.stride ?? b.cols ?? n) + c);
    });
  };
  let held = $state<string | null>(null);
  function kdown(x: ExecView, key: number) {
    if (!x.exec) return;
    held = `${x.slot}.${key}`;
    engine.fire({ cmd: 'executor_key', executor: x.exec.id, key, pressed: true });
  }
  function kup(x: ExecView, key: number) {
    if (!x.exec || held !== `${x.slot}.${key}`) return;
    held = null;
    engine.fire({ cmd: 'executor_key', executor: x.exec.id, key, pressed: false });
  }
</script>

<div class="cw" bind:clientWidth={W} bind:clientHeight={H}>
  <div class="surface" style="width:{ux * con.cols}px;height:{uy * con.rows}px;grid-template-columns:repeat({con.cols},1fr);grid-template-rows:repeat({con.rows},1fr)">
    {#each con.blocks as b, bi (bi)}
      {@const size = sizeOf(b)}
      <div class="blk {b.kind}" class:s={size === 'S'} style="grid-column:{b.x + 1} / span {b.w};grid-row:{b.y + 1} / span {b.h};{b.cols ? `grid-template-columns:repeat(${b.cols},1fr)` : `grid-template-columns:repeat(${b.count},1fr)`}">
        {#each views(b) as x (x.slot)}
          {#if b.kind === 'knobs'}
            <KnobExec {x} {page} look={(b.h * uy) / (b.rows ?? 1) >= 96 ? 'dial' : 'tile'} {size} />
          {:else if b.kind === 'faders'}
            <ExecutorStrip {x} {page} keysShown={0} />
          {:else if b.kind === 'pads'}
            {@const k = b.key ?? 0}
            <button type="button" class="pad" class:run={x.running} class:empty={!x.exec} class:sel={held === `${x.slot}.${k}`}
              onpointerdown={() => kdown(x, k)} onpointerup={() => kup(x, k)} onpointerleave={() => kup(x, k)}>
              <span class="m num">{x.slot}</span>{#if size !== 'S'}<span class="nm">{x.name}</span>{/if}
            </button>
          {:else}
            {@const k = b.key ?? 0}
            <button type="button" class="tile c key" class:sel={held === `${x.slot}.${k}`} disabled={!x.exec}
              onpointerdown={() => kdown(x, k)} onpointerup={() => kup(x, k)} onpointerleave={() => kup(x, k)}>{x.exec ? keyLabel(execKeys(x.exec)[k] ?? 'empty') : ''}{#if size === 'L'}<span class="m kn">{x.slot}</span>{/if}</button>
          {/if}
        {/each}
      </div>
    {/each}
  </div>
  {#if con.device}<span class="m dev" class:on={online}>{con.name}</span>{/if}
</div>

<style>
  .cw { height: 100%; display: flex; align-items: flex-start; justify-content: center; padding: 4px; position: relative; overflow: hidden; }
  .surface { display: grid; gap: 4px; }
  .blk { display: grid; gap: 2px; min-width: 0; min-height: 0; position: relative; padding: 2px; background: #101010; border: 1px solid #262626; border-radius: 3px; }
  .bl { position: absolute; top: -1px; right: 4px; font-size: 8px; color: #6d6d6d; pointer-events: none; z-index: 1; }
  .faders > :global(.col) { min-height: 0; }
  .pad { display: flex; flex-direction: column; justify-content: space-between; align-items: flex-start; padding: 3px 4px; background: #1d1d1d; border: 1px solid #333; border-radius: 3px; color: #ddd; min-width: 0; overflow: hidden; touch-action: none; }
  .pad .num { font-size: 9px; color: var(--dim); }
  .pad .nm { font-size: 10px; max-width: 100%; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .pad.run { background: #1e3a22; border-color: var(--run); }
  .pad.empty { opacity: .35; }
  .pad.sel { background: var(--sel-bg); }
  .key { font-size: 11px; position: relative; touch-action: none; min-height: 0; }
  .key:disabled { opacity: .3; }
  .kn { position: absolute; top: 2px; left: 4px; font-size: 8px; color: var(--dim); }
  .dev { position: absolute; right: 6px; bottom: 3px; font-size: 9px; color: #777; }
  .dev::before { content: '● '; color: #555; }
  .dev.on::before { color: var(--run); }
</style>
