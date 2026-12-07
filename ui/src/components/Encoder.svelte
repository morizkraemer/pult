<script lang="ts">
  // One encoder: drag up/down (or sideways) or use the mouse wheel. It sends
  // relative turns (nudges), so every fixture keeps its own offset, as on MA3.
  // It follows one finger and sends at most once per frame.
  import { summed } from '../lib/frame';
  // `text` replaces the percentage, for encoders that are not 0..100 (BPM,
  // phase). `format` shows the value another way (slot name, degrees) and
  // still follows the finger.
  let { name, value, active, inactive = false, text, format, onNudge }:
    { name: string; value: number | undefined; active: boolean; inactive?: boolean; text?: string;
      format?: (v: number) => string; onNudge: (delta: number) => void } = $props();
  let el: HTMLDivElement;
  let last: { x: number; y: number; id: number } | null = null;
  // Shows the finger's value between the engine's updates.
  let held = $state<number | null>(null);
  const shown = $derived(held ?? value);
  const out = summed((d) => onNudge(d));

  function down(e: PointerEvent) {
    if (last) return;
    el.setPointerCapture(e.pointerId);
    last = { x: e.clientX, y: e.clientY, id: e.pointerId };
    held = text === undefined ? value ?? 0 : null;
  }
  function move(e: PointerEvent) {
    if (!last || e.pointerId !== last.id) return;
    // 250 px of travel = full range; fine enough for touch, quick for a mouse.
    const d = (last.y - e.clientY + (e.clientX - last.x)) / 250;
    if (Math.abs(d) < 0.002) return;
    last = { x: e.clientX, y: e.clientY, id: e.pointerId };
    if (text === undefined) held = Math.max(0, Math.min(1, (held ?? 0) + d));
    out.push(d);
  }
  function up(e: PointerEvent) {
    if (!last || e.pointerId !== last.id) return;
    out.flush();
    last = null; held = null;
  }
  function wheel(e: WheelEvent) {
    e.preventDefault();
    onNudge(-Math.sign(e.deltaY) * (e.shiftKey ? 0.1 : 0.01));
  }
  const p = $derived(Math.round((shown ?? 0) * 100));
</script>

<div class="enc" bind:this={el} role="slider" tabindex="0" aria-label={name} aria-valuemin={0} aria-valuemax={100} aria-valuenow={p}
  onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up} onwheel={wheel}>
  <span class="ring" style="background:conic-gradient({active ? 'var(--prog)' : inactive ? '#9b6a63' : '#555'} 0 {p}%, #2a2a2a {p}% 100%)"><span></span></span>
  <div class="txt"><div class="dim">{name}</div><div class="m v {active ? 'pg' : ''}">{text ?? (shown === undefined ? '–' : format ? format(shown) : p)}</div></div>
</div>

<style>
  .enc { display: flex; align-items: center; gap: 10px; background: #161616; border: 1px solid #262626; padding: 0 10px; min-width: 0; touch-action: none; cursor: ns-resize; }
  .ring { width: 44px; height: 44px; flex: none; border-radius: 50%; display: flex; align-items: center; justify-content: center; }
  .ring span { width: 36px; height: 36px; border-radius: 50%; background: #161616; }
  .txt { min-width: 0; font-size: 11px; }
  .v { font-size: 16px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
