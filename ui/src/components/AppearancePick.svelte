<script lang="ts">
  // Pick an appearance for an object (MA3: the Appearance field in an object's
  // settings, or the cue sheet's Appearance column). None takes it off; New opens
  // the Appearance editor on the first free number.
  import { engine } from '../lib/engine.svelte';
  import { screens } from '../lib/screen.svelte';
  import { firstFreeLook } from '../lib/appearance';
  import Look from './Look.svelte';

  let { value, onPick, noneLabel = 'None' }: { value: number | null | undefined; onPick: (id: number | null) => void; noneLabel?: string } = $props();
  const list = $derived(engine.show?.appearances ?? []);
</script>

<div class="ap">
  <button type="button" class="t none" class:on={value == null} onclick={() => onPick(null)}><span class="l">{noneLabel}</span></button>
  {#each list as a (a.id)}
    <button type="button" class="t" class:on={value === a.id} onclick={() => onPick(a.id)}><Look look={a} inset={3} below={14} /><span class="n">{a.id}</span><span class="l">{a.name}</span></button>
  {/each}
  <button type="button" class="t new" onclick={() => (screens.popup = { kind: 'appearance', id: firstFreeLook(list) })}><span class="l">+ New</span></button>
</div>

<style>
  .ap { display: grid; grid-template-columns: repeat(auto-fill, minmax(72px, 1fr)); gap: 3px; }
  .t { position: relative; height: 48px; background: #363636; border: 0; color: #fff; text-align: left; padding: 4px 5px; display: flex; flex-direction: column; justify-content: space-between; overflow: hidden; font: inherit; }
  .t > span { position: relative; text-shadow: 0 0 2px #000, 0 0 3px #000; }
  .t .n { font: 9px var(--mono); color: rgba(255, 255, 255, .8); }
  .t .l { font-size: 11px; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .t.on { box-shadow: inset 0 0 0 2px var(--sel); }
  .t.on .l { color: var(--sel); }
  .t.none, .t.new { background: #1f1f1f; border: 1px solid #333; justify-content: center; }
  .t.none .l, .t.new .l { color: #bdbdbd; font-weight: 400; text-shadow: none; }
</style>
