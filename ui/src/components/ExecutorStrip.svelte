<script lang="ts">
  // One executor column: label, Go / Flash / Off, fader. The label tap
  // does its Display tap function (Select by default), or completes the
  // command line (Store, Assign, Delete …).
  import Look from './Look.svelte';
  import { darkText, execLook } from '../lib/appearance';
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { execKeys, keyFunctionsFor, keyLabel, speedMasterOf, type ExecView } from '../lib/executors';
  import Fader from './Fader.svelte';
  import ExecBody from './ExecBody.svelte';
  import ExecLabel from './ExecLabel.svelte';
  import { modeFor } from '../lib/execDisplay';
  import { holdAction } from '../lib/swipey.svelte';
  import { executorMenu, isMenuPress, holdSetup } from '../lib/executorPopup';
  import { rights } from '../lib/rights.svelte';
  import { screenKey, seqOfExec } from '../lib/cueList.svelte';
  import { displayTap, holdsTap } from '../lib/execTap';

  // keysShown: how many of the executor's keys fit (the Playbacks window drops keys when executors get narrow).
  // keyBelow: the key sits under the fader (as on the surface's hardware).
  // shape: draw a greyed fader even when empty (the Surfaces editor preview shows the console's shape).
  // bare: in a spread whose display is on another executor: only keys and fader here.
  let { x, page, compact = false, keysShown = 4, narrow, shape = false, keyBelow = false, bare = false }: { x: ExecView; page: number; compact?: boolean; keysShown?: number; narrow?: boolean; shape?: boolean; keyBelow?: boolean; bare?: boolean } = $props();
  const e = $derived(x.exec);
  const selected = $derived(e != null && ui.selectedExecutor === e.id);
  const ref = $derived({ page, slot: x.slot });
  const look = $derived(execLook(engine.show, e));
  const mode = $derived(modeFor(engine.show, x));
  const stack = $derived(mode !== 'name');

  const words = $derived(`Executor ${e?.fixed ? e.page : page}.${x.slot}`);
  const typing = () => !!ui.line.trim() || !!ui.pick;
  const tap = displayTap(() => e, () => words);
  function fader(v: number) {
    if (!e) return;
    if (e.assignment === 'grand_master') engine.fire({ cmd: 'grand_master', value: v });
    else engine.fire({ cmd: 'fader', ...ref, value: v });
  }
  // Keys do what the executor's key config says; the engine handles press and release.
  const keys = $derived(execKeys(e).slice(0, Math.max(0, keysShown)));
  let held = $state<number | null>(null);
  // The release goes to the executor that was pressed, even if the page
  // changed in between (a held Flash must let go).
  let heldExec: number | null = null;
  function press(ev: PointerEvent, i: number) {
    if (isMenuPress(ev)) return; // right-click opens the settings, never fires
    // MA3: with a command typed (Edit, Store, Assign …) an executor key
    // completes it with this executor instead of pressing (same as the
    // controller keys and pads), also on an empty executor.
    if (typing()) { ui.object(words); return; }
    if (!e) return;
    // MA3 Select / Load / Goto: the screen does them (select, cue list).
    if (screenKey(e, keys[i], (ev.currentTarget as Element).getBoundingClientRect())) return;
    held = i; heldExec = e.id;
    engine.fire({ cmd: 'executor_key', executor: e.id, key: i, pressed: true });
  }
  // The fader area takes a typed command instead of moving (or typing a value).
  let zoneTook = false;
  function faderZone(ev: PointerEvent) {
    zoneTook = false;
    if (isMenuPress(ev) || !typing()) return;
    ev.stopPropagation(); ev.preventDefault();
    zoneTook = true;
    ui.object(words);
  }
  function faderClick(ev: MouseEvent) {
    if (!zoneTook) return;
    zoneTook = false;
    ev.stopPropagation(); ev.preventDefault();
  }
  function release(i: number) {
    if (held !== i || heldExec == null) return;
    engine.fire({ cmd: 'executor_key', executor: heldExec, key: i, pressed: false });
    held = null; heldExec = null;
  }
  // The engine runs keys on sequence executors; on masters only Learn on an
  // speed master (tap tempo) does something.
  // A Load key is lit while its sequence has a cue loaded.
  const loaded = $derived.by(() => { const s = seqOfExec(e); return s != null && engine.snap?.state.loaded?.[String(s)] != null; });
  const usable = (k: string) => !!e && k !== 'empty' && keyFunctionsFor(e.assignment, engine.show, e.fader).some((f) => f.id === k);
</script>

<!-- Right-click anywhere on the executor (label, keys, fader) opens its settings. -->
<div class="col" class:kb={keyBelow} data-fslot={x.slot} role="group" oncontextmenu={(ev) => executorMenu(ev, e && rights.canProgram ? e.id : null)}>
  {#if !bare}<button type="button" class="lcd" class:stack={stack && !compact} class:fix={e?.fixed} class:sel={selected} class:run={x.running} class:empty={!e} class:lk={!!look} class:dk={darkText(look)} onclick={tap.click}
    onpointerdown={tap.down} onpointerup={tap.up} onpointerleave={tap.up} onpointercancel={tap.up}
    use:holdAction={rights.canProgram && !holdsTap(engine.show, e) ? holdSetup : null}>
    {#if look}<Look {look} inset={4} below={16} />{/if}
    <ExecLabel {x} {page} level={false} />
    {#if stack && !compact}<ExecBody {x} {mode} />{/if}
  </button>{/if}
  {#if !compact}
    {#if keys.length}<div class="keys" style="grid-template-columns:repeat({Math.min(keys.length, 4)},minmax(0,1fr))">
      {#each keys as k, i}
        <button type="button" class="tile c {(k === 'go' && x.running) || (k === 'select_executor' && selected) || (k === 'load' && loaded) ? 'run' : ''} {held === i ? 'sel' : ''}" disabled={!usable(k) && !typing()}
          onpointerdown={(ev) => press(ev, i)} onpointerup={() => release(i)} onpointerleave={() => release(i)} onpointercancel={() => release(i)}>{keyLabel(k)}</button>
      {/each}
    </div>{/if}
    <!-- With a command typed, the fader area completes it too (as the knobs do), also on an empty executor. -->
    <div class="fz" role="presentation" onpointerdowncapture={faderZone} onclickcapture={faderClick}>
    {#if e && e.assignment !== 'empty'}
      <Fader value={x.level} onChange={fader} onRelease={e?.release && e.release !== 'stay' ? (double_tap) => engine.fire({ cmd: 'fader_release', ...ref, double_tap }) : undefined} label="Executor {page}.{x.slot} fader" {narrow} running={x.running} />
    {:else if shape}
      <div class="ghost" aria-hidden="true"><Fader value={0} onChange={() => {}} label="Executor {page}.{x.slot} fader (empty)" narrow /></div>
    {:else}
      <div class="nofader"></div>
    {/if}
    </div>
  {/if}
</div>

<style>
  .col { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .lcd { height: 48px; flex: none; text-align: left; padding: 4px 6px; background: #1b1b1b; border: 1px solid var(--tile-line); border-radius: 2px;
    display: flex; flex-direction: column; color: #e0e0e0; min-width: 0; }
  .lcd.run { border-top: 3px solid var(--run); }
  /* Short tile: the cue stack / level display gives way first (down to the plain label), then the fader, so the key always shows. */
  .lcd.stack { height: 112px; flex-shrink: 1000; min-height: 48px; overflow: hidden; gap: 1px; }
  .col.col > .fz > :global(.fader) { flex: 1 1 40px; }
  /* MA3: the executor label shows its sequence's appearance. */
  .lcd.lk { position: relative; overflow: hidden; }
  .lcd.lk > :global(*) { position: relative; text-shadow: 0 0 2px #000, 0 0 3px #000; }
  .lcd.lk.dk > :global(*) { color: #111; text-shadow: 0 0 2px rgba(255, 255, 255, .6); }
  .lcd.lk.sel { box-shadow: inset 0 0 0 2px var(--sel); }
  .lcd.sel { border-color: var(--sel-line); background: var(--sel-bg); }
  .lcd.empty { opacity: .4; }
  /* The empty fader takes a tap (a typed command completes, see faderZone); the stand-in fader in it does not move. */
  .ghost { flex: 1; min-height: 0; display: flex; flex-direction: column; opacity: .55; }
  .ghost > :global(*) { pointer-events: none; }
  /* Fixed executors show on every page (board 13: dashed frame, FIX tag). */
  .lcd.fix { border-style: dashed; border-color: #6a6a6a; }
  .keys { display: grid; gap: 2px; }
  .col.kb .keys { order: 2; }
  .keys .tile { height: 46px; font-size: 11px; touch-action: none; } /* a slide must not cancel a flash */
  .keys .tile:disabled { opacity: 1; color: #8a8a8a; }
  .fz { display: contents; }
  .nofader { flex: 1; background: #111; border: 1px solid #1d1d1d; }
</style>
