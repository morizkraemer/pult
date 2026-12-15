<script lang="ts">
  // Forms window (board 19A): MA3-style shapes for the edited phaser. Tap a
  // form: the attributes the editor edits get new steps in the edited
  // layer; speed and phase stay. With no phaser yet, it starts one drawn by
  // the form on the picked attribute (focused encoder or touched values).
  import { phaserEdit as pe } from '../lib/phaserEdit.svelte';
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { FORMS, type Form } from '../lib/phaserForms';
  import type { PoolHead } from '../lib/layout';
  import type { Tile } from '../lib/types';
  import Pool from '../components/Pool.svelte';

  let { head }: { head?: PoolHead } = $props();

  const hasSel = $derived((engine.snap?.state.programmer.selection.length ?? 0) > 0);
  let last = $state<Form | null>(null);
  const tiles = $derived<Tile[]>(FORMS.map((f, i) => ({ id: i + 1, label: f, state: last === f ? 'sel' : '' })));

  async function tap(id: number) {
    const f = FORMS[id - 1];
    if (!f) return;
    // No phaser on the encoder bar's feature group in the programmer: the
    // form starts one, on the picked attribute only (see pe.startForm).
    const editsPreset = pe.ref !== null && 'preset' in pe.ref && pe.chosen !== null;
    if (!pe.phaser || (!pe.hasFeaturePhaser && !editsPreset)) {
      if (!hasSel) { ui.echo = { text: 'Select fixtures first: a form starts a phaser on the selection', error: true }; return; }
      await pe.startForm(f);
    } else {
      pe.form(f);
      pe.flush();
    }
    last = f;
  }
</script>

<Pool title="Forms" bare {head} {tiles} columns={0} minSlots={FORMS.length} fixed onTap={tap} />
