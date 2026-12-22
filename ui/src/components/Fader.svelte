<script lang="ts">
  // Vertical touch fader, drawn as a level bar (Moriz picked look A, 16 Dec):
  // the whole fader fills from the bottom, a bright line marks the level and
  // the number sits on top (tap it for the calculator). No knob to aim for,
  // the whole bar is the touch target. Green while its executor runs.
  // Drag anywhere on the track; the value follows the
  // finger relative to where it went down, so touching does not jump. Each
  // fader follows one finger, so several faders can move at once.
  import { latest } from '../lib/frame';
  import { startDrag, TAP_SLOP, type Drag } from '../lib/drag';
  import { calc } from '../lib/calc.svelte';
  import { focus } from '../lib/focus.svelte';
  // narrow: the window decides from its layout size (grid cells, lib/winSize), so a fader
  // slims the same on every screen; without it the fader's own width in px decides.
  let { value, onChange, onRelease, label = '', narrow: slim, running = false }: { value: number; onChange: (v: number) => void; /** The finger left the fader (executor On release); doubleTap: the second of two quick taps that did not move it. */ onRelease?: (doubleTap: boolean) => void; label?: string; narrow?: boolean; running?: boolean } = $props();
  let fw = $state(0);
  const narrow = $derived(slim ?? (fw > 0 && fw <= 84));
  let track: HTMLDivElement;
  let start: { y: number; v: number } | null = null;
  let drag: Drag | null = null;
  // While a finger is on it, show the finger, not the engine's echo.
  let held = $state<number | null>(null);
  const shown = $derived(held ?? value);
  // Two quick taps without a drag between them (executor On release "Double tap").
  const TAP_MS = 350;
  let downAt = 0, dragged = false, tappedAt = -Infinity;
  const out = latest((v: number) => onChange(v));

  function down(e: PointerEvent) {
    if (drag || e.button !== 0) return; // a second finger on the same fader is ignored
    start = { y: e.clientY, v: value };
    held = value;
    downAt = e.timeStamp; dragged = false;
    drag = startDrag(track, e, { move, end });
  }
  function move(e: PointerEvent) {
    if (!start) return;
    const h = track.clientHeight;
    if (Math.abs(e.clientY - start.y) > TAP_SLOP) dragged = true;
    const v = Math.max(0, Math.min(1, start.v + (start.y - e.clientY) / h));
    held = v;
    out.push(v);
  }
  function end(e: PointerEvent | null, cancelled: boolean) {
    const tap = !!e && !cancelled && !dragged && e.timeStamp - downAt < TAP_MS;
    const double = tap && downAt - tappedAt < TAP_MS;
    tappedAt = tap && !double ? e.timeStamp : -Infinity;
    out.flush();
    start = null; held = null; drag = null;
    onRelease?.(double);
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

<div class="fader" class:narrow class:run={running} bind:this={track} bind:clientWidth={fw} role="slider" tabindex="0" aria-label={label} aria-valuemin={0} aria-valuemax={100}
  aria-valuenow={Math.round(shown * 100)} onpointerdown={down} onkeydown={key}>
  <div class="fill" style="height:{shown * 100}%"></div>
  <button type="button" class="num m" aria-label="Type a value for {label}" onpointerdown={(e) => e.stopPropagation()} onclick={typeIn}>{Math.round(shown * 100)}</button>
</div>

<style>
  .fader { position: relative; flex: 1; min-height: 0; overflow: hidden; border-radius: 2px; background: #161616; touch-action: none;
    /* Its width comes from the layout, never from the number inside it. */
    contain: inline-size; }
  .fill { position: absolute; left: 0; right: 0; bottom: 0; background: #2a2a2a; border-top: 2px solid #cfcfcf; }
  .run .fill { background: #24352a; border-top-color: var(--run); }
  .num { position: absolute; left: 0; right: 0; top: 4px; margin: 0 auto; width: max-content; min-width: 34px; min-height: 26px; padding: 0 4px;
    font-size: 13px; color: #d6d6d6; background: none; border: 1px solid transparent; border-radius: 2px; }
  .num:hover, .num:active { border-color: var(--tile-line); background: var(--tile); }
  .narrow .num { font-size: 10px; min-width: 0; padding: 0; }
</style>
