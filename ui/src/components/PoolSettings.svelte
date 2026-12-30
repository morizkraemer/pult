<script lang="ts">
  // A preset's editor, or a shape's own settings (Swipey Settings).
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { POOL_COLOR } from '../lib/poolColors';
  import BigPop from './BigPop.svelte';
  import PresetEditor from './PresetEditor.svelte';

  const at = $derived(ui.poolSettings);
  const p = $derived(at?.pool === 'preset' ? engine.show?.presets.find((x) => x.id === at.id) : undefined);
  const sh = $derived(at?.pool === 'shape' ? engine.show?.shapes?.find((x) => x.id === at.id) : undefined);
  const close = () => (ui.poolSettings = null);
  const lock = (id: number, on: boolean) => void engine.send({ cmd: 'edit', op: 'lock', pool: 'shape', id, lock: on }).catch((e: Error) => (ui.echo = { text: e.message, error: true }));
</script>

{#if p}
  {#key p.id}<PresetEditor {p} onClose={close} />{/key}
{:else if sh}
  <BigPop size="card" no="Shape {sh.id}" name={sh.name} color={POOL_COLOR.presets} words="Shape {sh.id}" onClose={close}
    cells={[{ k: 'Lock', v: sh.lock ? 'Locked' : 'Off', on: !!sh.lock, run: () => lock(sh.id, !sh.lock) }]}>
    <p>A locked shape can be used, not changed. To change it, unlock it here or make a copy (Copy Shape {sh.id} At …).</p>
  </BigPop>
{/if}

<style>
  p { margin: 0; padding: 16px 20px 20px; font-size: 13px; line-height: 1.45; color: #b8b8b8; }
</style>
