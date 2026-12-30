<script lang="ts">
  // MA3 MAtricks editor (Edit MAtricks n): name and appearance on top, then
  // the MAtricks window's own controls on the stored object. Every change is
  // stored at once; the programmer keeps its MAtricks, and cue lines that use
  // this object follow.
  import { movable } from '../lib/movable';
  import { matricks, type MatricksSource, type StoredMatricks } from '../lib/matricksState.svelte';
  import { NO_MATRICKS, type Matricks } from '../lib/types';
  import { ui } from '../lib/ui.svelte';
  import MatricksWindow from '../windows/MatricksWindow.svelte';
  import AppearanceField from './AppearanceField.svelte';
  import Icon from './Icon.svelte';

  let { id, onClose }: { id: number; onClose: () => void } = $props();
  const obj = $derived(matricks.pool.find((x) => x.id === id));
  async function change(f: Partial<Omit<StoredMatricks, 'id'>>) {
    try { await matricks.change(id, f); } catch (e) { ui.echo = { text: (e as Error).message, error: true }; }
  }
  const plain = () => structuredClone(NO_MATRICKS);
  const source: MatricksSource = {
    get m(): Matricks { return obj?.matricks ?? plain(); },
    set: (m) => void change({ matricks: m }),
    reset: () => void change({ matricks: plain() }),
  };
</script>

<div use:movable class="pop" role="dialog" aria-label="MAtricks editor">
  <div class="ph">MAtricks editor<span class="dim">{id} {obj?.name ?? ''} · Edit MAtricks {id}</span><span style="flex:1"></span>
    <button type="button" class="btn" onclick={onClose} aria-label="Close"><Icon n="close" /></button></div>
  {#if obj}
    <div class="top">
      <label class="f"><span class="k">Name</span><input value={obj.name} placeholder="MAtricks {id}"
        onchange={(e) => change({ name: e.currentTarget.value.trim() })} onkeydown={(e) => { if (e.key === 'Enter') e.currentTarget.blur(); }} /></label>
      <div class="f"><span class="k">Appearance</span><AppearanceField value={obj.appearance} onPick={(n) => change({ appearance: n })} /></div>
    </div>
    <div class="body"><MatricksWindow {source} title="MAtricks" /></div>
  {:else}
    <p class="dim none">There is no MAtricks {id}.</p>
  {/if}
</div>

<style>
  .pop { position: fixed; z-index: 21; left: 50%; top: 6%; transform: translateX(-50%); width: min(820px, 96vw); height: min(640px, 86vh);
    background: #171717; border: 1px solid #444; box-shadow: 0 12px 40px rgba(0, 0, 0, .7); display: flex; flex-direction: column; font-size: 12px; overflow: hidden; }
  .ph { height: 40px; flex: none; display: flex; align-items: center; gap: 8px; padding: 0 4px 0 12px; background: #202020; border-bottom: 1px solid #333; font-weight: 600; color: #e0e0e0; }
  .ph .dim { font-weight: 400; font-size: 11px; }
  .btn { height: 32px; min-width: 40px; background: #1f1f1f; border: 1px solid #363636; color: #d6d6d6; border-radius: 2px; padding: 0 12px; }
  .top { flex: none; display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; padding: 6px 8px; border-bottom: 1px solid #2a2a2a; }
  .f { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .k { flex: none; color: #a8a8a8; }
  input { flex: 1; min-width: 0; height: 40px; background: #0f0f0f; border: 1px solid #444; color: var(--bright); padding: 0 10px; font: inherit; font-size: 13px; user-select: text; }
  .body { flex: 1; min-height: 0; }
  .none { padding: 12px; }
</style>
