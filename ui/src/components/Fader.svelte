<script lang="ts">
  // Vertical touch fader. Drag anywhere on the track; the value follows the
  // finger relative to where it went down, so touching does not jump. Each
  // fader follows one finger, so several faders can move at once.
  import { latest } from '../lib/frame';
  import { startDrag, type Drag } from '../lib/drag';
  import { calc } from '../lib/calc.svelte';
  import { focus } from '../lib/focus.svelte';
  // narrow: the window decides from its layout size (grid cells, lib/winSize), so a fader
  // slims the same on every screen; without it the fader's own width in px decides.
  let { value, onChange, label = '', narrow: slim, running = false }: { value: number; onChange: (v: number) => void; label?: string; narrow?: boolean; running?: boolean } = $props();
  // PROTOTYPE: look variant for the screenshot round (localStorage pult.faderLook).
  const look = (() => { try { return localStorage.getItem('pult.faderLook') ?? ''; } catch { return ''; } })();
  let fw = $state(0);
  const narrow = $derived(slim ?? (fw > 0 && fw <= 84));
  let track: HTMLDivElement;
  let start: { y: number; v: number } | null = null;
  let drag: Drag | null = null;
  // While a finger is on it, show the finger, not the engine's echo.
  let held = $state<number | null>(null);
  const shown = $derived(held ?? value);
  const out = latest((v: number) => onChange(v));

  function down(e: PointerEvent) {
    if (drag || e.button !== 0) return; // a second finger on the same fader is ignored
    start = { y: e.clientY, v: value };
    held = value;
    drag = startDrag(track, e, { move, end });
  }
  function move(e: PointerEvent) {
    if (!start) return;
    const h = track.clientHeight;
    const v = Math.max(0, Math.min(1, start.v + (start.y - e.clientY) / h));
    held = v;
    out.push(v);
  }
  function end() {
    out.flush();
    start = null; held = null; drag = null;
  }
  $effect(() => () => drag?.stop());
  // The number under the fader opens the calculator (MA3 fader pop-up: tap = calculator).
  function typeIn(e: MouseEvent) {
    const at = (e.currentTarget as Element).getBoundingClientRect();
    // Also the focused value: a browse encoder moves this fader.
    focus.set({ id: `fader:${label}`, label: label || 'Fader', text: () => `${Math.round(value * 100)} %`,
      turn: (d) => onChange(Math.max(0, Math.min(1, value + d))), calc: () => open(at) });
    open(at);
  }
  function open(at: DOMRect) {
    calc.open({
      title: label || 'Fader', value: Math.round(value * 1000) / 10, min: 0, max: 100, unit: '%',
      anchor: at,
      specials: [{ label: 'Full', sub: '100 %', run: () => onChange(1) }, { label: 'Half', sub: '50 %', run: () => onChange(0.5) }, { label: 'Zero', sub: '0 %', run: () => onChange(0) }],
      apply: (v) => onChange(v / 100),
    });
  }
  function key(e: KeyboardEvent) {
    const step = e.shiftKey ? 0.1 : 0.01;
    if (e.key === 'ArrowUp') onChange(Math.min(1, value + step));
    else if (e.key === 'ArrowDown') onChange(Math.max(0, value - step));
    else return;
    e.preventDefault();
  }
</script>

<div class="fader" class:narrow class:run={running} class:lA={look === 'A'} class:lB={look === 'B'} class:lC={look === 'C'} bind:this={track} bind:clientWidth={fw} role="slider" tabindex="0" aria-label={label} aria-valuemin={0} aria-valuemax={100}
  aria-valuenow={Math.round(shown * 100)} onpointerdown={down} onkeydown={key}>
  {#if look === 'A'}
    <div class="fa"><div class="fill" style="height:{shown * 100}%"></div>
      <button type="button" class="num m" aria-label="Type a value for {label}" onpointerdown={(e) => e.stopPropagation()} onclick={typeIn}>{Math.round(shown * 100)}</button></div>
  {:else if look === 'B'}
    <div class="fb"><div class="rail"><div class="fill" style="height:{shown * 100}%"></div></div>
      <button type="button" class="cap m" style="bottom:{shown * 100}%" aria-label="Type a value for {label}" onpointerdown={(e) => e.stopPropagation()} onclick={typeIn}>{Math.round(shown * 100)}</button></div>
  {:else if look === 'C'}
    <div class="fc"><button type="button" class="num m" aria-label="Type a value for {label}" onpointerdown={(e) => e.stopPropagation()} onclick={typeIn}>{Math.round(shown * 100)}</button>
      <div class="pill"><div class="fill" style="height:{shown * 100}%"></div></div></div>
  {:else}
  <div class="in"><div class="rail"><div class="fill" style="height:{shown * 100}%"></div><div class="knob" style="bottom:calc({shown * 100}% - 9px)"></div></div>
  <button type="button" class="val m" aria-label="Type a value for {label}" onpointerdown={(e) => e.stopPropagation()} onclick={typeIn}>{Math.round(shown * 100)}</button></div>
  {/if}
</div>

<style>
  .fader { flex: 1; min-height: 0; display: flex; background: #161616; border: 1px solid #262626; touch-action: none;
    /* Its width comes from the layout, never from the number inside it. */
    contain: inline-size; }
  .in { flex: 1; display: flex; align-items: stretch; gap: 24px; padding: 18px 0 18px 22px; }
  .rail { position: relative; width: 6px; background: #242424; }
  .fill { position: absolute; left: 0; right: 0; bottom: 0; background: #6a6a6a; }
  .knob { position: absolute; left: -17px; width: 40px; height: 18px; border-radius: 2px; background: #bdbdbd; }
  .val { align-self: flex-start; font-size: 13px; color: #d6d6d6; min-width: 34px; min-height: 30px; padding: 0 4px; background: none;
    border: 1px solid transparent; border-radius: 2px; }
  .val:hover, .val:active { border-color: var(--tile-line); background: var(--tile); }
  /* Narrow (small Playbacks or Masters window): centred rail, slimmer knob, no number. */
  .narrow .in { justify-content: center; padding-left: 0; gap: 0; }
  .narrow .knob { left: -11px; width: 28px; }
  .narrow .val { display: none; }
  /* Prototype looks: no frame around the fader (no box in a box). */
  .lA, .lB, .lC { background: none; border-color: transparent; }
  /* A: the whole fader is the bar. No knob: the fill's top edge is the level, the number sits in the bar. */
  .fa { position: relative; flex: 1; overflow: hidden; border-radius: 2px; background: #161616; }
  .fa .fill { position: absolute; left: 0; right: 0; bottom: 0; background: #2a2a2a; border-top: 2px solid #cfcfcf; }
  .run .fa .fill { background: #24352a; border-top-color: var(--run); }
  .fa .num { position: absolute; left: 0; right: 0; top: 4px; margin: 0 auto; width: max-content; min-width: 34px; min-height: 26px; padding: 0 4px;
    font-size: 13px; color: #d6d6d6; background: none; border: 1px solid transparent; border-radius: 2px; }
  .narrow .fa .num { font-size: 10px; min-width: 0; padding: 0; }
  /* B: thin rail, flat wide cap carrying the number. */
  .fb { position: relative; flex: 1; margin: 16px 4px; }
  .fb .rail { position: absolute; left: 50%; top: 0; bottom: 0; width: 4px; margin-left: -2px; background: #262626; border-radius: 2px; }
  .fb .fill { position: absolute; left: 0; right: 0; bottom: 0; background: #7a7a7a; border-radius: 2px; }
  .run .fb .fill { background: var(--run); }
  .fb .cap { position: absolute; left: 50%; width: min(100%, 64px); height: 28px; transform: translate(-50%, 50%); padding: 0;
    background: #d4d4d4; color: #161616; font-size: 12px; font-weight: 600; border: 0; border-radius: 3px; box-shadow: 0 1px 0 #000; }
  .narrow .fb .cap { font-size: 10px; }
  /* C: a rounded capsule filled from the bottom (phone volume style), number on top. */
  .fc { flex: 1; display: flex; flex-direction: column; align-items: center; gap: 4px; padding: 2px 0 6px; }
  .fc .num { min-height: 24px; min-width: 34px; padding: 0 4px; font-size: 13px; color: #d6d6d6; background: none; border: 1px solid transparent; border-radius: 2px; }
  .narrow .fc .num { font-size: 10px; min-width: 0; }
  .fc .pill { position: relative; flex: 1; width: min(100% - 8px, 40px); background: #1e1e1e; border-radius: 10px; overflow: hidden; }
  .fc .fill { position: absolute; left: 0; right: 0; bottom: 0; background: #6a6a6a; }
  .run .fc .fill { background: var(--run); }
</style>
