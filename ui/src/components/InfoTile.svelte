<script lang="ts">
  // Display only (Playbacks / playback bar setting): an executor as a
  // label, no keys or knobs, so all of the tile shows what the executor's
  // Display mode asks for. Wide tiles put the name on the left and the cue
  // stack / next cue / value on the right. Tap does its Display tap function
  // (Select by default) or completes a typed command, hold or right-click opens its settings.
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { cueNum, modeFor } from '../lib/execDisplay';
  import type { ExecView } from '../lib/executors';
  import { holdAction } from '../lib/swipey.svelte';
  import { executorMenu, openExecutor } from '../lib/executorPopup';
  import { rights } from '../lib/rights.svelte';
  import ExecBody from './ExecBody.svelte';
  import { displayTap, holdsTap } from '../lib/execTap';
  let { x, page }: { x: ExecView; page: number } = $props();
  const e = $derived(x.exec);
  const on = $derived(!!e && e.assignment !== 'empty');
  const selected = $derived(e != null && ui.selectedExecutor === e.id);
  const mode = $derived(modeFor(engine.show, x));
  const FN: Record<string, string> = { master: 'MST', crossfade: 'XF', rate: 'RATE', speed: 'SPD', temp: 'TMP' };
  const fn = $derived(!e ? '' : typeof e.assignment === 'object' && 'speed_master' in e.assignment ? 'SPEED' : FN[e.fader] ?? 'MST');
  const words = $derived(`Executor ${e?.fixed ? e.page : page}.${x.slot}`);
  let w = $state(0), h = $state(0);
  const short = $derived(h > 0 && h < 44);
  const wide = $derived(w >= 260 && mode !== 'name');
  const tap = displayTap(() => e, () => words);
  // One-line tile: what the sequence plays (cue → next, or the cue a fader
  // fade comes from → the cue it goes to, filling with the fade), or off.
  const pb = $derived(x.playback);
  const fade = $derived(pb?.crossfade != null && pb.from_cue_number != null ? pb.crossfade : null);
  const cues = $derived(!x.isSequence ? null : !pb ? 'off'
    : fade != null ? `${cueNum(pb.from_cue_number)} → ${cueNum(pb.cue_number)}`
    : pb.next_cue_number != null && pb.next_cue_number !== pb.cue_number ? `${cueNum(pb.cue_number)} → ${cueNum(pb.next_cue_number)}` : cueNum(pb.cue_number));
</script>

<button type="button" class="it" class:wide class:off={!on} class:run={x.running} class:sel={selected} class:short
  bind:clientWidth={w} bind:clientHeight={h} onclick={tap.click}
  onpointerdown={tap.down} onpointerup={tap.up} onpointerleave={tap.up} onpointercancel={tap.up}
  use:holdAction={e && rights.canProgram && !holdsTap(engine.show, e) ? () => openExecutor(e.id) : null}
  oncontextmenu={(ev) => executorMenu(ev, e && rights.canProgram ? e.id : null)}>
  <div class="l">
    <div class="hd"><span class="m num">{w > 0 && w < 70 ? x.slot : `${page}.${x.slot}`}</span>{#if short}<span class="nm1">{x.name}</span>{#if cues != null}<span class="m cq" class:fading={fade != null} class:dim={cues === 'off'} style:--p={fade != null ? `${Math.round(fade * 100)}%` : null}>{cues}{#if fade != null}<span class="cp">{Math.round(fade * 100)}%</span>{/if}</span>{/if}{#if on && !(w > 0 && w < 90)}<span class="m fn">{fn}</span>{/if}{:else if on && !(w > 0 && w < 90)}<span class="m fn">{fn}</span>{/if}{#if on && !(w > 0 && w < 90)}<span class="m pc" class:pcs={short}>{Math.round(x.level * 100)}%</span>{/if}</div>
    {#if !short}<div class="nm" class:sm={w > 0 && w < 120}>{x.name}</div>{/if}
    {#if short}{:else if mode === 'name' || (!wide && h < 70)}{#if x.isSequence}<div class="inf">{x.info}</div>{/if}
    {:else if !wide}<ExecBody {x} {mode} small />{/if}
  </div>
  {#if wide && !short}<div class="r"><ExecBody {x} {mode} small={h < 70} /></div>{/if}
</button>

<style>
  .it { flex: 1; width: 100%; height: 100%; min-width: 0; min-height: 0; display: flex; gap: 8px; text-align: left; padding: 4px 6px; background: #1b1b1b;
    border: 1px solid var(--tile-line); border-radius: 2px; color: #e0e0e0; overflow: hidden; align-items: stretch; }
  .it.run { border-top: 2px solid var(--run); }
  .it.sel { border-color: var(--sel-line); background: var(--sel-bg); }
  .it.off { opacity: .45; }
  .l { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; gap: 2px; overflow: hidden; }
  .wide .l { flex: 0 1 45%; }
  .r { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; overflow: hidden; border-left: 1px solid #2a2a2a; padding-left: 8px; }
  .hd { display: flex; gap: 6px; align-items: baseline; flex: none; }
  .num { font-size: 9px; color: var(--dim); }
  .fn { font-size: 9px; color: #c9b36a; }
  .pc { margin-left: auto; font-size: 10px; color: #e2b93b; }
  .nm { font-size: 14px; font-weight: 600; color: #f2f2f2; line-height: 1.2; flex: none; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; overflow-wrap: normal; word-break: normal; }
  .nm.sm { font-size: 12px; }
  .nm1 { font-size: 12px; font-weight: 600; color: #f2f2f2; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; min-width: 0; }
  .short { align-items: center; padding: 2px 6px; }
  .short .hd { align-items: center; }
  .short .nm1 { flex: 1 1 auto; }
  .short .l { flex: 1 1 auto; }
  .cq { flex: none; margin-left: auto; font-size: 11px; color: #e8e8e8; white-space: nowrap; padding: 1px 6px; border-radius: 2px; background: color-mix(in srgb, var(--run) 18%, transparent); }
  .cq.dim { color: #777; background: none; }
  .cq.fading { background: linear-gradient(to right, color-mix(in srgb, var(--run) 50%, transparent) var(--p), color-mix(in srgb, var(--run) 10%, transparent) var(--p)); }
  .cp { margin-left: 6px; font-size: 9px; color: #fff; }
  .short .fn { flex: none; }
  .pc.pcs { margin-left: 0; flex: none; min-width: 30px; text-align: right; }
  .inf { font-size: 10px; color: #a8a8a8; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; flex: none; }
</style>
