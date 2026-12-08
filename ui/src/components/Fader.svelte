<script lang="ts">
  // Vertical touch fader. Drag anywhere on the track; the value follows the
  // finger relative to where it went down, so touching does not jump. Each
  // fader follows one finger, so several faders can move at once.
  import { latest } from '../lib/frame';
  import { startDrag, type Drag } from '../lib/drag';
  let { value, onChange, label = '' }: { value: number; onChange: (v: number) => void; label?: string } = $props();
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
  function key(e: KeyboardEvent) {
    const step = e.shiftKey ? 0.1 : 0.01;
    if (e.key === 'ArrowUp') onChange(Math.min(1, value + step));
    else if (e.key === 'ArrowDown') onChange(Math.max(0, value - step));
    else return;
    e.preventDefault();
  }
</script>

<div class="fader" bind:this={track} role="slider" tabindex="0" aria-label={label} aria-valuemin={0} aria-valuemax={100}
  aria-valuenow={Math.round(shown * 100)} onpointerdown={down} onkeydown={key}>
  <div class="in"><div class="rail"><div class="fill" style="height:{shown * 100}%"></div><div class="knob" style="bottom:calc({shown * 100}% - 9px)"></div></div>
  <div class="val m">{Math.round(shown * 100)}</div></div>
</div>

<style>
  .fader { flex: 1; min-height: 0; display: flex; background: #161616; border: 1px solid #262626; touch-action: none; container-type: inline-size; }
  .in { flex: 1; display: flex; align-items: stretch; gap: 24px; padding: 18px 0 18px 22px; }
  .rail { position: relative; width: 6px; background: #242424; }
  .fill { position: absolute; left: 0; right: 0; bottom: 0; background: #6a6a6a; }
  .knob { position: absolute; left: -17px; width: 40px; height: 18px; border-radius: 2px; background: #bdbdbd; }
  .val { align-self: flex-start; font-size: 13px; color: #d6d6d6; min-width: 24px; }
  /* Narrow (small Playbacks or Masters window): centred rail, slimmer knob, no number. */
  @container (max-width: 84px) {
    .in { justify-content: center; padding-left: 0; gap: 0; }
    .knob { left: -11px; width: 28px; }
    .val { display: none; }
  }
</style>
