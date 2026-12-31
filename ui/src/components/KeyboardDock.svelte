<script lang="ts">
  // The floating screen keyboard (Moriz, 16 Dec): a pop-up over the desk for
  // the command line (ABC) and any text field on a touchscreen. It never
  // moves the UI. Drag it by its title bar; the spot is remembered on this
  // screen. The title bar echoes the field's text and cursor, so typing
  // stays readable wherever the keyboard sits. When it opens over the field
  // it types into, it moves out of the way (for that field only).
  import { clearCloses } from '../lib/popups.svelte';
  import { keyboard, keyboardPressed } from '../lib/keyboard.svelte';
  import { calc } from '../lib/calc.svelte';
  import ScreenKeyboard from './ScreenKeyboard.svelte';
  import { untrack } from 'svelte';
  import Icon from './Icon.svelte';

  const POS = 'pult.keyboard.pos';
  const TITLE = 30;
  let vw = $state(typeof innerWidth === 'number' ? innerWidth : 1440);
  let vh = $state(typeof innerHeight === 'number' ? innerHeight : 900);
  const size = $derived(keyboard.shown === 'full' && vw >= 600 ? 'full' : 'compact');
  // Hidden while the calculator is up: number entry is the calculator's.
  const show = $derived(!!keyboard.target && keyboard.docked && keyboard.mode !== 'hidden' && !calc.req);
  const W = $derived(Math.min(size === 'full' ? 960 : 620, vw));
  const H = $derived(Math.round(Math.min(size === 'full' ? 300 : 220, vh * 0.42)) + TITLE);

  type Pos = { x: number; y: number };
  function loadPos(): Pos | null {
    try { const p = JSON.parse(localStorage.getItem(POS) ?? 'null'); return p && Number.isFinite(p.x) && Number.isFinite(p.y) ? p : null; } catch { return null; }
  }
  /** Where the operator put it (centre x, top y), else bottom centre. */
  let saved = $state<Pos | null>(loadPos());
  /** Moved out of the field's way, until the next field or drag. */
  let dodge = $state<Pos | null>(null);

  const clampPos = (p: Pos): Pos => ({
    x: Math.max(W / 2, Math.min(vw - W / 2, p.x)),
    y: Math.max(0, Math.min(vh - H, p.y)),
  });
  const pos = $derived(clampPos(dodge ?? saved ?? { x: vw / 2, y: vh - H }));

  let text = $state({ before: '', sel: '', after: '', empty: '' });
  function read() {
    const t = keyboard.target;
    if (!t) return;
    // A password shows as dots, as in the field.
    const v = t.type === 'password' ? '•'.repeat(t.value.length) : t.value, a = t.selectionStart ?? v.length, b = t.selectionEnd ?? a;
    text = { before: v.slice(0, a), sel: v.slice(a, b), after: v.slice(b), empty: v ? '' : (t.placeholder || t.getAttribute('aria-label') || '') };
  }

  // A new field: if the keyboard would cover it, sit above or below it.
  $effect(() => {
    const t = keyboard.target;
    if (!show || !t) return;
    untrack(() => {
    dodge = null;
    const r = t.getBoundingClientRect();
    const p = clampPos(saved ?? { x: vw / 2, y: vh - H });
    const covers = r.bottom > p.y && r.top < p.y + H && r.right > p.x - W / 2 && r.left < p.x + W / 2;
    if (covers) {
      const below = r.bottom + 8, above = r.top - 8 - H;
      dodge = vh - below >= H ? { x: p.x, y: below } : above >= 0 ? { x: p.x, y: above } : { x: p.x, y: r.top > vh / 2 ? 0 : vh - H };
    }
    });
  });

  $effect(() => {
    if (!show) return;
    const t = keyboard.target;
    read();
    const on = () => read();
    t?.addEventListener('input', on);
    document.addEventListener('selectionchange', on);
    return () => { t?.removeEventListener('input', on); document.removeEventListener('selectionchange', on); };
  });

  // Drag by the title bar.
  let drag: { id: number; dx: number; dy: number } | null = null;
  function down(e: PointerEvent) {
    keyboardPressed();
    e.preventDefault();
    if ((e.target as Element).closest('button')) return;
    (e.currentTarget as Element).setPointerCapture(e.pointerId);
    drag = { id: e.pointerId, dx: e.clientX - pos.x, dy: e.clientY - pos.y };
  }
  function move(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.id) return;
    dodge = null;
    saved = clampPos({ x: e.clientX - drag.dx, y: e.clientY - drag.dy });
  }
  function up(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.id) return;
    drag = null;
    try { localStorage.setItem(POS, JSON.stringify(saved)); } catch { /* private mode */ }
  }
  // ✕ puts this keyboard away for this field (it comes back with the next one).
  function close() {
    const t = keyboard.target, c = keyboard.onClose;
    c?.();
    keyboard.detach();
    if (t && t.dataset.osk !== 'off') t.blur();
  }
  clearCloses(() => show, close);
</script>

<svelte:window bind:innerWidth={vw} bind:innerHeight={vh} />

{#if show}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="osk {size}" data-osk-root style="left: {pos.x - W / 2}px; top: {pos.y}px; width: {W}px; height: {H}px"
    onmousedown={(e) => e.preventDefault()}>
    <div class="tb" style="height: {TITLE}px" onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}>
      <span class="grip" aria-hidden="true"><Icon n="grip" /></span>
      <div class="echo" aria-hidden="true">{#if text.empty && !text.sel}<span class="caret"></span><span class="ph">{text.empty}</span>{:else}{text.before}<span class="sel" class:caret={!text.sel}>{text.sel}</span>{text.after}{/if}</div>
      <button type="button" class="x" aria-label="Close the screen keyboard" onclick={close}><Icon n="close" /></button>
    </div>
    <div class="keys"><ScreenKeyboard {size} /></div>
  </div>
{/if}

<style>
  .osk { position: fixed; z-index: 1000; display: flex; flex-direction: column; background: #141414; border: 1px solid #5a5a5a;
    box-shadow: 0 10px 40px rgba(0, 0, 0, .8); box-sizing: border-box; }
  .tb { display: flex; align-items: center; gap: 8px; padding: 0 0 0 8px; background: #1d1d1d; border-bottom: 1px solid #3a3a3a;
    cursor: grab; touch-action: none; user-select: none; -webkit-user-select: none; flex: none; }
  .tb:active { cursor: grabbing; }
  .grip { color: #777; font-size: 14px; }
  .echo { flex: 1; min-width: 0; white-space: pre; overflow: hidden; color: #ececec; font-family: ui-monospace, monospace; font-size: 15px;
    display: flex; align-items: center; justify-content: flex-end; pointer-events: none; }
  .echo { justify-content: flex-start; direction: ltr; }
  .ph { color: #666; }
  .sel { background: var(--sel-bg); color: var(--sel); }
  .sel.caret, .caret { display: inline-block; width: 0; height: 1.2em; border-left: 2px solid var(--sel); margin-right: -2px; background: none; }
  .x { width: 40px; height: 100%; background: none; border: 0; border-left: 1px solid #3a3a3a; color: #cfcfcf; font: inherit; font-size: 14px; }
  .x:active { background: #3d3d3d; }
  .keys { flex: 1; min-height: 0; }
</style>
