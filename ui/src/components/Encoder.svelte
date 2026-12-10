<script lang="ts">
  // One encoder tile (board A2): function strip on top, ring with the
  // resolution letter, name and value, and the step strip (one entry per
  // programmer step, the current one lit). Drag up/down (or sideways) or
  // use the mouse wheel. It sends relative turns (nudges), so every fixture
  // keeps its own offset, as on MA3. It follows one finger and sends at
  // most once per frame.
  import { summed } from '../lib/frame';
  import { startDrag, type Drag } from '../lib/drag';
  // `text` replaces the percentage, for encoders that are not 0..100 (BPM,
  // phase). `format` shows the value another way (slot name, degrees) and
  // still follows the finger.
  // Gestures (Moriz, 9 Dec; calculator canvas board B): a tap selects the
  // tile for a hardware encoder (`onTap`, yellow frame when `focused`), a
  // double tap opens the calculator (`onDouble`), a drag turns it.
  // (MA3: a tap opens the calculator, hold + circle turns.)
  // Board F (calculator canvas, Moriz 10 Dec): only the ring turns on a
  // drag; the rest of the tile is tap / double tap, and `keys` (quick
  // values) sit in the free space: beside the value (`keyMode` side, L),
  // in a row under it (row, M), or not at all (S). Coarse / Fine is the
  // RES key in the settings column now (`fine` scales the preview).
  let { onTap, onDouble, focused = false, name, value, active, inactive = false, text, format, onNudge, fn, onFn, fine = false, keys = [], keyMode = 'side', steps, color, phased = false, idle = false, turned = false, marks = [] }:
    { onTap?: () => void; onDouble?: (el: HTMLElement) => void; focused?: boolean; name: string; value: number | undefined; active: boolean; inactive?: boolean; text?: string;
      format?: (v: number) => string; onNudge: (delta: number) => void;
      /** Function strip ("Dimmer · Dim ▾"); `onFn` opens its list. */
      fn?: string; onFn?: (e: MouseEvent) => void;
      /** Fine resolution (the finger preview moves a tenth). */
      fine?: boolean;
      /** Quick values (board F). */
      keys?: { label: string; run: () => void; on?: boolean; wide?: boolean; title?: string }[];
      keyMode?: 'side' | 'row' | 'none';
      steps?: { text: string; on: boolean; ghost: boolean; more?: boolean }[];
      /** Ring colour (the layer's), else programmer red. */
      color?: string;
      /** The attribute runs as a phaser (values in more than one step). */
      phased?: boolean;
      /** Nothing to turn in this layer (no phaser moves it). */
      idle?: boolean;
      /** A controller encoder just moved it (a short flash). */
      turned?: boolean;
      /** MA3 markers: colours of the kinds of programmer data on it. */
      marks?: string[] } = $props();
  let el: HTMLDivElement;
  let last: { x: number; y: number } | null = null;
  // Where the finger went down: under 6 px of travel it is a tap, not a turn.
  let start: { x: number; y: number; t: number; moved: boolean; ring: boolean } | null = null;
  let lastTap = 0;
  let drag: Drag | null = null;
  // Shows the finger's value between the engine's updates.
  let held = $state<number | null>(null);
  const shown = $derived(held ?? value);
  const out = summed((d) => onNudge(d));

  function down(e: PointerEvent) {
    if (drag || e.button !== 0) return;
    const t = e.target as HTMLElement;
    if (t.closest('.fn, .qk')) return;
    const ring = !!t.closest('.ring');
    last = { x: e.clientX, y: e.clientY };
    start = { x: e.clientX, y: e.clientY, t: performance.now(), moved: false, ring };
    held = ring && text === undefined ? value ?? 0 : null;
    drag = startDrag(el, e, { move, end });
  }
  function move(e: PointerEvent) {
    if (!last || !start) return;
    if (!start.moved) {
      if (Math.hypot(e.clientX - start.x, e.clientY - start.y) < 6) return;
      start.moved = true;
      last = { x: e.clientX, y: e.clientY };
      return;
    }
    // Off the ring a drag only cancels the tap.
    if (!start.ring) return;
    // 250 px of travel = full range; fine enough for touch, quick for a mouse.
    const d = (last.y - e.clientY + (e.clientX - last.x)) / 250;
    if (Math.abs(d) < 0.002) return;
    last = { x: e.clientX, y: e.clientY };
    if (text === undefined) held = Math.max(0, Math.min(1, (held ?? 0) + d * (fine ? 0.1 : 1)));
    out.push(d);
  }
  function end(_e?: PointerEvent | null, cancelled = false) {
    out.flush();
    const s0 = cancelled ? null : start;
    last = null; held = null; drag = null; start = null;
    if (!s0 || s0.moved || performance.now() - s0.t > 600) return;
    const now = performance.now();
    if (now - lastTap < 350) { lastTap = 0; onDouble?.(el); }
    else { lastTap = now; onTap?.(); }
  }
  $effect(() => () => drag?.stop());
  function wheel(e: WheelEvent) {
    e.preventDefault();
    onNudge(-Math.sign(e.deltaY) * (e.shiftKey ? 0.1 : 0.01));
  }
  const p = $derived(Math.round(Math.max(0, Math.min(1, shown ?? 0)) * 100));
  // Three short keys (0 50 100) sit in a row; longer ones (Center −90° +90°)
  // put the first on its own row.
  const sideThree = $derived(keys.length === 3 && !keys.some((k) => k.wide) && keys.every((k) => k.label.length <= 3));
  // Long values (gobo names) get a smaller font and up to two lines.
  const shownText = $derived(text ?? (shown === undefined ? '–' : format ? format(shown) : String(p)));
  const ring = $derived(idle ? '#3a3a3a' : active ? color ?? 'var(--prog)' : inactive ? '#9b6a63' : '#555');
</script>

<div class="enc" class:focused class:ms={phased} class:idle class:turned bind:this={el} role="slider" tabindex="0" aria-label={name} aria-valuemin={0} aria-valuemax={100} aria-valuenow={p}
  onpointerdown={down} onwheel={wheel}>
  {#if fn !== undefined}
    <button type="button" class="fn" style="border-top:2px solid {active && !idle ? color ?? 'var(--prog)' : '#2a2a2a'}" disabled={!onFn} onclick={(e) => onFn?.(e)}>{fn}</button>
  {/if}
  <div class="body" class:row={keyMode === 'row' && keys.length} class:side={keyMode === 'side' && keys.length}>
    <span class="ring" title="Drag to turn" style="background:conic-gradient({ring} 0 {idle ? 0 : p}%, #2a2a2a {idle ? 0 : p}% 100%)"><span class="grip">⇕</span></span>
    <div class="txt">
      <div class="nm dim">{name}{#each marks as c, i (i)}<i class="mk" style="background:{c}"></i>{/each}</div>
      <div class="m v" class:long={shownText.length > 9} class:pg={active && !color} style={active && color ? `color:${color}` : ''} title={shownText}>{shownText}</div>
      {#if steps?.length}
        <div class="sd">{#each steps as s, i (i)}<span class:on={s.on} class:ghost={s.ghost} class:more={s.more}>{s.text}</span>{/each}</div>
      {/if}
    </div>
    {#if keys.length && keyMode === 'side'}
      <div class="qk side" class:three={sideThree}>{#each keys as k, i (k.label)}<button type="button" class:on={k.on} class:wide={k.wide || (keys.length === 3 && !sideThree && i === 0)} title={k.title ?? k.label} tabindex={-1} onclick={(e) => { k.run(); (e.currentTarget as HTMLElement).blur(); }}>{k.label}</button>{/each}</div>
    {/if}
  </div>
  {#if keys.length && keyMode === 'row'}
    <div class="qk rowk">{#each keys.slice(0, 3) as k (k.label)}<button type="button" class:on={k.on} title={k.title ?? k.label} tabindex={-1} onclick={(e) => { k.run(); (e.currentTarget as HTMLElement).blur(); }}>{k.label}</button>{/each}</div>
  {/if}
</div>

<style>
  .enc { display: flex; flex-direction: column; background: #161616; border: 1px solid #262626; border-radius: 2px; min-width: 0; min-height: 0;
    overflow: hidden; touch-action: none; cursor: pointer; }
  .enc.ms { border-color: #4a3d66; }
  /* Selected for a hardware encoder (focused value). */
  /* Outline paints over the function strip, so the frame is even all round. */
  .enc.focused { border-color: var(--sel); outline: 1px solid var(--sel); outline-offset: -2px; }
  .enc.turned { border-color: var(--sel-line); background: var(--sel-bg); }
  .enc.idle .txt { opacity: .55; }
  .fn { height: 18px; flex: none; display: flex; align-items: center; padding: 0 6px; font-size: 10px; color: #a8a8a8; background: #1b1b1b;
    border: 0; border-bottom: 1px solid #262626; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; text-align: left; cursor: pointer; }
  .fn:disabled { cursor: default; }
  .body { flex: 1; min-height: 0; display: flex; align-items: center; gap: 8px; padding: 0 6px; }
  /* Only the ring turns on a drag (board F). */
  .ring { width: 52px; height: 52px; flex: none; border-radius: 50%; display: flex; align-items: center; justify-content: center; cursor: ns-resize;
    box-shadow: 0 0 0 1px #333; }
  .ring > span { width: 40px; height: 40px; border-radius: 50%; background: #161616; border: 0; padding: 0; font-size: 13px; color: #6a6a6a;
    display: flex; align-items: center; justify-content: center; }
  .txt { min-width: 0; flex: 1; font-size: 11px; }
  .mk { display: inline-block; width: 6px; height: 6px; border-radius: 1px; margin-left: 4px; vertical-align: middle; }
  .nm { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .v { font-size: 15px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .v.long { font-size: 12px; white-space: normal; line-height: 1.2; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; word-break: break-word; }
  .sd { display: flex; gap: 2px; padding-top: 3px; min-width: 0; }
  .sd span { flex: 1 1 0; min-width: 0; height: 18px; border: 1px solid #2e2e2e; border-radius: 2px; font-family: var(--mono); font-size: 9px; color: #8f8f8f;
    display: flex; align-items: center; justify-content: center; white-space: nowrap; overflow: hidden; padding: 0 2px; }
  .sd span.on { border-color: var(--sel); color: var(--sel); background: var(--sel-bg); }
  .sd span.ghost { border-style: dashed; color: #6f6f6f; }
  .sd span.on.ghost { color: var(--sel); }
  /* "+k": steps outside the window. */
  /* With keys beside it the ring is a bit smaller, so the value keeps room. */
  .body.side { gap: 6px; padding-right: 4px; }
  .body.side .ring { width: 44px; height: 44px; }
  .body.side .ring > span { width: 34px; height: 34px; }
  .qk button { min-width: 0; height: 100%; background: #1f1f1f; border: 1px solid #363636; border-radius: 2px; color: #d6d6d6; font-size: 10.5px;
    padding: 0 2px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; cursor: pointer; }
  .qk button:active { filter: brightness(1.5); }
  .qk button:focus, .qk button:focus-visible { outline: none; }
  .qk button.on { border-color: var(--sel); color: var(--sel); background: var(--sel-bg); }
  /* Grows with the tile (40 %), 2 columns; 3 plain keys sit in a row. */
  .qk.side { flex: none; width: clamp(76px, 40%, 160px); align-self: center; display: grid; grid-template-columns: 1fr 1fr; grid-auto-rows: 30px; gap: 3px; padding: 5px 0; }
  .qk.side.three { grid-template-columns: repeat(3, minmax(0, 1fr)); grid-auto-rows: 40px; }
  .qk.side .wide { grid-column: 1 / -1; }
  .qk.rowk { flex: none; display: flex; gap: 3px; height: 26px; padding: 0 5px 5px; }
  .qk.rowk button { flex: 1; }
  .sd span.more { flex: 0 0 auto; border-color: transparent; color: #6f6f6f; }
</style>
