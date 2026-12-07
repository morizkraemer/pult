<script lang="ts">
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { FEATURE_GROUPS, fixtureAttributes, orderAttributes, programmerAttributes, SHORT } from '../lib/attributes';
  import Encoder from './Encoder.svelte';

  const show = $derived(engine.show);
  const prog = $derived(engine.snap?.state.programmer);
  const selection = $derived(prog?.selection ?? []);
  const selAttrs = $derived(show ? new Set(selection.flatMap((id) => fixtureAttributes(show, id))) : new Set<string>());
  const encoders = $derived(orderAttributes(selAttrs).filter((a) => ui.featureGroup.attributes.includes(a) || (ui.featureGroup.name === 'Control' && !FEATURE_GROUPS.slice(0, -1).some((g) => g.attributes.includes(a)))));
  const touched = $derived(show && prog ? programmerAttributes(show, prog.lines, prog.values) : new Map());

  // First selected fixture that has the attribute stands for the selection, as on MA3.
  function valueOf(a: string): number | undefined {
    const id = selection.find((f) => show && fixtureAttributes(show, f).includes(a));
    if (id === undefined) return undefined;
    return prog?.values[id]?.[a] ?? engine.snap?.fixtures?.[id]?.[a];
  }
  const isActive = (a: string) => selection.some((id) => touched.get(id)?.has(a));
  const set = (a: string) => (v: number) => engine.fire({ cmd: 'set_attribute', attribute: a, value: v });
</script>

<section class="win bar" aria-label="Encoder bar">
  <div class="fgs">
    {#each FEATURE_GROUPS as g}
      {@const any = [...selAttrs].some((a) => g.attributes.includes(a))}
      <button type="button" class="tile c {ui.featureGroup === g ? 'sel' : ''} {any || !selection.length ? '' : 'emp'}" onclick={() => (ui.featureGroup = g)}>{g.name}</button>
    {/each}
  </div>
  <div class="encs">
    {#if !selection.length}
      <div class="hint dim">Select fixtures or a group to get encoders.</div>
    {:else if !encoders.length}
      <div class="hint dim">The selection has no {ui.featureGroup.name} attributes.</div>
    {:else}
      {#each encoders.slice(0, 6) as a (a)}
        <Encoder name={SHORT[a] ?? a} value={valueOf(a)} active={isActive(a)} onChange={set(a)} />
      {/each}
    {/if}
  </div>
</section>

<style>
  .bar { height: 92px; flex: none; flex-direction: row; gap: 2px; padding: 3px; }
  .fgs { width: 370px; flex: none; display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 2px; }
  .fgs .tile { height: 41px; }
  .encs { flex: 1; display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: 2px; }
  .hint { grid-column: 1 / -1; align-self: center; padding: 0 12px; }
</style>
