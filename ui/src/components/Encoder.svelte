<script lang="ts">
  // One encoder: drag up/down (or sideways) or use the mouse wheel.
  let { name, value, active, onChange }: { name: string; value: number | undefined; active: boolean; onChange: (v: number) => void } = $props();
  let el: HTMLDivElement;
  let start: { x: number; y: number; v: number } | null = null;
  let held = $state<number | null>(null);
  const shown = $derived(held ?? value);

  function down(e: PointerEvent) {
    el.setPointerCapture(e.pointerId);
    start = { x: e.clientX, y: e.clientY, v: value ?? 0 };
    held = value ?? 0;
  }
  function move(e: PointerEvent) {
    if (!start) return;
    // 250 px of travel = full range; fine enough for touch, quick for a mouse.
    const d = (start.y - e.clientY + (e.clientX - start.x)) / 250;
    held = Math.max(0, Math.min(1, start.v + d));
    onChange(held);
  }
  function up() { start = null; held = null; }
  function wheel(e: WheelEvent) {
    e.preventDefault();
    onChange(Math.max(0, Math.min(1, (value ?? 0) - Math.sign(e.deltaY) * (e.shiftKey ? 0.1 : 0.01))));
  }
  const p = $derived(Math.round((shown ?? 0) * 100));
</script>

<div class="enc" bind:this={el} role="slider" tabindex="0" aria-label={name} aria-valuemin={0} aria-valuemax={100} aria-valuenow={p}
  onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up} onwheel={wheel}>
  <span class="ring" style="background:conic-gradient({active ? 'var(--prog)' : '#555'} 0 {p}%, #2a2a2a {p}% 100%)"><span></span></span>
  <div class="txt"><div class="dim">{name}</div><div class="m v {active ? 'pg' : ''}">{shown === undefined ? '–' : p}</div></div>
</div>

<style>
  .enc { display: flex; align-items: center; gap: 10px; background: #161616; border: 1px solid #262626; padding: 0 10px; min-width: 0; touch-action: none; cursor: ns-resize; }
  .ring { width: 44px; height: 44px; flex: none; border-radius: 50%; display: flex; align-items: center; justify-content: center; }
  .ring span { width: 36px; height: 36px; border-radius: 50%; background: #161616; }
  .txt { min-width: 0; font-size: 11px; }
  .v { font-size: 16px; }
</style>
