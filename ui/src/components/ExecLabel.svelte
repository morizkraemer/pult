<script lang="ts">
  // The executor's display text, shared by every executor style (lib/execLabel):
  // two rows (name + level, then cue / state), or one row when short.
  // The executor number shows only while a command is typed.
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { execLabel } from '../lib/execLabel';
  import { exclusiveGroup, type ExecView } from '../lib/executors';

  // level: show the level (off where a fader or dial right next to it shows it).
  // one: one row (short tiles); otherwise two.
  // kind: a tiny mark of the control (fader, knob or key) at the end of
  // row 1 (Display-only tiles, where no fader or dial shows it).
  let { x, page, level = true, one = false, kind }: { x: ExecView; page: number; level?: boolean; one?: boolean; kind?: 'fader' | 'knob' | 'key' } = $props();
  const L = $derived(execLabel(engine.show, engine.snap, x));
  const e = $derived(x.exec);
  const xg = $derived(exclusiveGroup(engine.show, e));
  const typing = $derived(!!ui.line.trim() || !!ui.pick);
  let w = $state(0);
  const narrow = $derived(w > 0 && w < 90);
  const wide = $derived(w >= 200);
  const num = $derived(`${e?.fixed ? e.page : page}.${x.slot}`);
  const lvWant = $derived(level && L.level !== '');
  // One row: fill the width with as much as fits instead of dropping things
  // (Moriz: a bit crowded beats missing info). Name keeps ~5 letters; then
  // the cue number, the level, the cue text / "off" (ellipsized), › next;
  // the name takes what is left.
  const fit = $derived.by(() => {
    const all = { num: true, lv: lvWant, text: true, next: !narrow, chipMax: 9999 };
    if (!one || w <= 0 || typeof document === 'undefined') return all;
    const sans = getComputedStyle(document.body).fontFamily, mono = getComputedStyle(document.documentElement).getPropertyValue('--mono') || 'monospace';
    const nmFont = `600 ${narrow ? 11 : 13}px ${sans}`;
    let rem = w - 13 - (typing || !e ? tw(narrow ? String(x.slot) : num, `9px ${mono}`) + 5 : 0) - (kind ? 12 : 0) - (e?.fixed && !narrow ? 22 : 0) - (xg && !narrow ? 22 : 0);
    rem -= Math.min(tw(L.name, nmFont), tw(L.name.slice(0, 5) + '…', nmFont));
    const out = { num: false, lv: false, text: false, next: false };
    const ln = L.line;
    let chip = false, textPx = 0;
    const take = (px: number) => { if (px <= rem) { rem -= px; return true; } return false; };
    if (ln?.num && take(15 + tw(ln.num, `10px ${mono}`))) { out.num = true; chip = true; }
    if (lvWant) out.lv = take(5 + tw((L.fn ? L.fn + ' ' : '') + L.level, `11px ${mono}`));
    // Cue text: whole if it fits, else ellipsized but never under ~5 letters (no "o…").
    if (ln?.text) {
      const full = tw(ln.text, `11px ${sans}`) + 5, min = Math.min(full, tw(ln.text.slice(0, 5) + '…', `11px ${sans}`) + 5);
      if (rem >= (chip ? 0 : 15) + min) { if (!chip) { rem -= 15; chip = true; } out.text = true; textPx = Math.min(rem, full); rem -= textPx; }
    }
    if (ln?.next && chip && !narrow) out.next = take(8 + tw('› ' + ln.next, `10px ${mono}`));
    return { ...out, chipMax: w - 13 - Math.min(tw(L.name, nmFont), tw(L.name.slice(0, 5) + '…', nmFont)) - (out.lv ? 5 + tw((L.fn ? L.fn + ' ' : '') + L.level, `11px ${mono}`) : 0) - (kind ? 12 : 0) };
  });
  const lv = $derived(fit.lv);
  let cv: CanvasRenderingContext2D | null = null;
  function tw(t: string, font: string): number {
    cv ??= document.createElement('canvas').getContext('2d');
    if (!cv) return t.length * 7;
    cv.font = font;
    return Math.ceil(cv.measureText(t).width);
  }
  const p = $derived(L.line?.progress != null ? `${Math.round(L.line.progress * 100)}%` : null);
</script>

<div class="el" class:one class:narrow bind:clientWidth={w}>
  <div class="r1">
    {#if typing || !e}<span class="m num" class:lit={typing}>{narrow ? x.slot : num}</span>{/if}
    <span class="nm">{L.name}</span>
    {#if one && L.line && (fit.num || fit.text)}{@render line(true)}{/if}
    {#if e?.fixed && !narrow}<span class="tag fx">FIX</span>{/if}
    {#if xg && !narrow}<span class="tag xg" title="Exclusive group {xg}">X{xg}</span>{/if}
    {#if lv}<span class="m lv" class:full={L.full}>{#if L.fn}<span class="fn">{L.fn}</span>{/if}{L.level}</span>{/if}
    {#if kind}<span class="mkb" class:solo={!lv}>{@render mark()}</span>{/if}
  </div>
  {#if !one}
    {#if L.line}{@render line(false)}{:else}<div class="r2 empty"></div>{/if}
  {/if}
</div>

{#snippet line(inline: boolean)}
  <div class="r2 {L.line?.tone ?? ''}" class:inline class:fading={p != null} style:--p={p} style:max-width={inline ? `${Math.max(0, fit.chipMax)}px` : null}>
    {#if L.line?.num && (!inline || fit.num)}<span class="m cn">{L.line.num}</span>{/if}
    {#if !(inline && narrow && L.line?.num) && (!inline || fit.text)}<span class="ct">{L.line?.text}</span>{/if}
    {#if L.line?.next && !narrow && (!inline || fit.next)}<span class="nx"><span class="m">› {L.line.next}</span>{#if wide && !inline && L.line.nextName}<span class="nn">{L.line.nextName}</span>{/if}</span>{/if}
  </div>
{/snippet}

{#snippet mark()}
  <svg class="mk" viewBox="0 0 10 12" aria-label={kind}>
    {#if kind === 'fader'}<rect x="4" y="0.5" width="2" height="11" rx="1" /><rect x="1" y="5" width="8" height="3" rx="1" class="cap" />
    {:else if kind === 'knob'}<path d="M2.2 9.3 A4 4 0 1 1 7.8 9.3" class="arc" /><line x1="5" y1="6" x2="5" y2="2.4" class="ptr" />
    {:else}<rect x="1" y="2" width="8" height="8" rx="1.5" class="sq" />{/if}
  </svg>
{/snippet}

<style>
  .mk { flex: none; width: 9px; height: 11px; align-self: center; fill: #5c5c5c; }
  .mk .cap { fill: #8a8a8a; }
  .mk .arc, .mk .ptr { fill: none; stroke: #7a7a7a; stroke-width: 1.6; stroke-linecap: round; }
  .mk .sq { fill: none; stroke: #7a7a7a; stroke-width: 1.4; }
  .mkb { flex: none; display: flex; align-self: center; margin-left: 2px; }
  .mkb.solo { margin-left: auto; }
  .el { display: flex; flex-direction: column; gap: 2px; min-width: 0; flex: none; }
  .r1 { display: flex; align-items: baseline; gap: 5px; min-width: 0; height: 17px; }
  .one .r1 { align-items: center; height: auto; overflow: hidden; }
  .one .nm { min-width: 2em; flex: 1 1 auto; }
  .one .r2.inline { min-width: 0; }
  .num { flex: none; font-size: 9px; color: var(--dim); }
  .num.lit { color: #111; background: #c9b36a; padding: 0 3px; border-radius: 1px; align-self: center; }
  .nm { flex: 0 1 auto; min-width: 2.5em; font-size: 13px; font-weight: 600; color: #f2f2f2; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .narrow .nm { font-size: 11px; }
  .lv { flex: none; margin-left: auto; font-size: 11px; color: #e2b93b; }
  .lv.full { color: #6f6f6f; }
  .fn { font-size: 8px; color: #c9b36a; margin-right: 3px; letter-spacing: .03em; }
  .tag { flex: none; padding: 0 3px; font-size: 8px; border-radius: 1px; align-self: center; }
  .fx { color: #111; background: #9a9a9a; }
  .xg { color: #9fc4e8; border: 1px solid #4a6a8a; }
  .r2 { display: flex; align-items: baseline; gap: 5px; min-width: 0; height: 16px; font-size: 11px; color: #d6d6d6; padding: 0 4px; margin: 0 -4px; border-radius: 2px; }
  .r2.empty { height: 16px; }
  .r2.inline { flex: none; overflow: hidden; height: auto; margin: 0 0 0 auto; padding: 1px 5px; background: color-mix(in srgb, var(--run) 16%, transparent); }
  .r2.inline ~ .lv, .r2.inline ~ .tag { margin-left: 2px; }
  .r2.inline.dim { background: none; }
  .cn { flex: none; font-size: 10px; color: var(--run); }
  .ct { min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .nx { flex: none; margin-left: auto; font-size: 10px; color: #8a8a8a; white-space: nowrap; }
  .inline .nx { margin-left: 2px; }
  .nn { margin-left: 5px; font-size: 11px; color: #777; }
  .r2.dim { color: #707070; }
  .r2.load .cn, .r2.load .ct { color: #e2b93b; }
  .r2.warn .ct { color: #e8775a; }
  .r2.value .ct { color: #e2b93b; font-family: var(--mono); }
  .r2.fading { background: linear-gradient(to right, color-mix(in srgb, var(--run) 45%, transparent) var(--p), color-mix(in srgb, var(--run) 8%, transparent) var(--p)); }
</style>
