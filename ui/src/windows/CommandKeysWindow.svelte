<script lang="ts">
  import { engine } from '../lib/engine.svelte';
  import CommandKeys from '../components/CommandKeys.svelte';
  import { cellsContext, layoutPx } from '../lib/winSize';

  import { ownMode, pickedKeys } from '../lib/smallKeys';
  import type { WindowSettings } from '../lib/layout';

  let { settings = {} }: { settings?: WindowSettings } = $props();

  // Short window (by grid cells, lib/winSize): the keys get the room, the status lines go.
  const winCells = cellsContext();
  let rawH = $state(0);
  const short = $derived(rawH > 0 && layoutPx(winCells, 0, rawH).h <= 520);

  const picked = $derived(ownMode(settings) ? pickedKeys(settings) : null);
  const show = $derived(engine.show);
  const prog = $derived(engine.snap?.state.programmer);
  const sourceText = $derived((prog?.sources ?? []).map((s) => 'group' in s
    ? `Group ${s.group} ${show?.groups.find((g) => g.id === s.group)?.name ?? ''}`.trim()
    : `Fixture ${s.fixture}`).join(' + '));
  const sel = $derived(engine.snap?.selection);
  const stepText = $derived(prog?.step != null && sel ? `Next/Prev: step ${prog.step + 1} of ${sel.steps} · fixture ${sel.active.join(' + ')}` : '');
  const inactiveCount = $derived((prog?.inactive_lines?.length ?? 0) + Object.keys(prog?.inactive_values ?? {}).length);
  const inactiveText = $derived(inactiveCount ? `${inactiveCount} inactive programmer entr${inactiveCount === 1 ? 'y' : 'ies'}: on stage, not stored` : '');
  const clearHint = 'Clear: selection, then active values go inactive, then everything.';
</script>

<div class="wrap" class:short bind:clientHeight={rawH}>
<div class="kp"><CommandKeys fill {picked} /></div>
<!-- Fixed four-line status: every line is always there (blank when empty) and never wraps,
     so a line coming or going can't move the keys above. Full text in the tooltip. -->
{#if !picked}<div class="status">
  <div class="ln" title={`${prog?.selection.length ?? 0} selected${sourceText ? ' · ' + sourceText : ''}`}><span class="yl">{prog?.selection.length ?? 0} selected</span>{#if sourceText} · {sourceText}{/if}</div>
  <div class="ln yl" title={stepText}>{stepText || '\u00a0'}</div>
  <div class="ln pgi" title={inactiveText}>{inactiveText || '\u00a0'}</div>
  <div class="ln dim" title={clearHint}>{clearHint}</div>
</div>{/if}
</div>

<style>
  .wrap { height: 100%; display: flex; flex-direction: column; overflow: hidden; contain: size; }
  .kp { flex: 1; min-height: 0; }
  .short .status { display: none; }
  .status { flex: none; box-sizing: border-box; height: calc(4 * 1.5em + 16px); padding: 8px 10px; font-size: 11px; line-height: 1.5; border-top: 1px solid var(--line); overflow: hidden; contain: size; }
  .ln { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
</style>
