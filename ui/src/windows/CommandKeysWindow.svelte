<script lang="ts">
  import { engine } from '../lib/engine.svelte';
  import CommandKeys from '../components/CommandKeys.svelte';

  const show = $derived(engine.show);
  const prog = $derived(engine.snap?.state.programmer);
  const sourceText = $derived((prog?.sources ?? []).map((s) => 'group' in s
    ? `Group ${s.group} ${show?.groups.find((g) => g.id === s.group)?.name ?? ''}`.trim()
    : `Fixture ${s.fixture}`).join(' + '));
  const sel = $derived(engine.snap?.selection);
  const stepText = $derived(prog?.step != null && sel ? `Next/Prev: step ${prog.step + 1} of ${sel.steps} · fixture ${sel.active.join(' + ')}` : '');
  const inactiveCount = $derived((prog?.inactive_lines?.length ?? 0) + Object.keys(prog?.inactive_values ?? {}).length);
</script>

<div class="wrap">
<div class="kp"><CommandKeys fill /></div>
<div class="status">
  <div><span class="yl">{prog?.selection.length ?? 0} selected</span>{#if sourceText} · {sourceText}{/if}</div>
  {#if stepText}<div class="yl">{stepText}</div>{/if}
  {#if inactiveCount}<div class="pgi">{inactiveCount} inactive programmer entr{inactiveCount === 1 ? 'y' : 'ies'}: on stage, not stored</div>{/if}
  <div class="dim">Clear: selection, then active values go inactive, then everything.</div>
</div>
</div>

<style>
  .wrap { height: 100%; display: flex; flex-direction: column; overflow: hidden; container-type: size; }
  .kp { flex: 1; min-height: 0; }
  /* Short window: the keys get the room, the status lines go. */
  @container (max-height: 520px) { .status { display: none; } }
  .status { padding: 8px 10px; font-size: 11px; line-height: 1.5; border-top: 1px solid var(--line); }
</style>
