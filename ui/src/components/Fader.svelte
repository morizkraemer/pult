<script lang="ts">
  // Vertical touch fader. Drag anywhere on the track; the value follows the
  // finger relative to where it went down, so touching does not jump. Each
  // fader follows one finger, so several faders can move at once.
  import { latest } from '../lib/frame';
  let { value, onChange, label = '' }: { value: number; onChange: (v: number) => void; label?: string } = $props();
  let track: HTMLDivElement;
  let start: { y: number; v: number; id: number } | null = null;
  // While a finger is on it, show the finger, not the engine's echo.
  let held = $state<number | null>(null);
  const shown = $derived(held ?? value);
  const out = latest((v: number) => onChange(v));

  function down(e: PointerEvent) {
    if (start) return; // a second finger on the same fader is ignored
    track.setPointerCapture(e.pointerId);
    start = { y: e.clientY, v: value, id: e.pointerId };
    held = value;
  }
  function move(e: PointerEvent) {
    if (!start || e.pointerId !== start.id) return;
    const h = track.clientHeight;
    const v = Math.max(0, Math.min(1, start.v + (start.y - e.clientY) / h));
    held = v;
    out.push(v);
  }
  function up(e: PointerEvent) {
    if (!start || e.pointerId !== start.id) return;
    out.flush();
    start = null; held = null;
  }
  function key(e: KeyboardEvent) {
    const step = e.shiftKey ? 0.1 : 0.01;
    if (e.key === 'ArrowUp') onChange(Math.min(1, value + step));
    else if (e.key === 'ArrowDown') onChange(Math.max(0, value - step));
    else return;
    e.preventDefault();
  }
</script>

<div class="fader" bind:this={track} role="slider" tabindex="0" aria-label={label} aria-valuemin={0} aria-valuemax={100}
  aria-valuenow={Math.round(shown * 100)} onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up} onkeydown={key}>
  <div class="rail"><div class="fill" style="height:{shown * 100}%"></div><div class="knob" style="bottom:calc({shown * 100}% - 9px)"></div></div>
  <div class="val m">{Math.round(shown * 100)}</div>
</div>

<style>
  .fader { flex: 1; min-height: 0; display: flex; align-items: stretch; gap: 24px; padding: 18px 0 18px 22px; background: #161616;
    border: 1px solid #262626; touch-action: none; }
  .rail { position: relative; width: 6px; background: #242424; }
  .fill { position: absolute; left: 0; right: 0; bottom: 0; background: #6a6a6a; }
  .knob { position: absolute; left: -17px; width: 40px; height: 18px; border-radius: 2px; background: #bdbdbd; }
  .val { align-self: flex-start; font-size: 13px; color: #d6d6d6; min-width: 24px; }
</style>
