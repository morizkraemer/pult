<script lang="ts">
  // Groups, Sequences, Phasers and Views pools. A tap with an empty command
  // line does the pool's default action; with Store, Assign … typed it
  // completes the command (ui.object), as on MA3.
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { screens } from '../lib/screen.svelte';
  import type { WindowSettings } from '../lib/layout';
  import type { Tile } from '../lib/types';
  import Pool from '../components/Pool.svelte';

  let { kind, settings = {} }: { kind: 'groups' | 'sequences' | 'phasers' | 'views'; settings?: WindowSettings } = $props();

  const show = $derived(engine.show);
  const prog = $derived(engine.snap?.state.programmer);
  const running = $derived(new Set(engine.snap?.playbacks.filter((p) => !p.releasing).map((p) => p.sequence) ?? []));
  const usedPhasers = $derived(new Set((prog?.lines ?? []).flatMap((l) => ('phaser' in l.content ? [l.content.phaser] : []))));

  const tiles = $derived.by<Tile[]>(() => {
    switch (kind) {
      case 'groups': return (show?.groups ?? []).map((g) => ({ id: g.id, label: g.name, state: prog?.sources?.some((s) => 'group' in s && s.group === g.id) ? 'sel' : '' }));
      case 'sequences': return (show?.sequences ?? []).map((s) => ({ id: s.id, label: s.name, state: running.has(s.id) ? 'run' : '' }));
      case 'phasers': return (show?.phasers ?? []).map((p) => ({ id: p.id, label: p.name, state: usedPhasers.has(p.id) ? 'sel' : '' }));
      case 'views': return screens.views.map((v) => ({ id: v.id, label: v.name || `View ${v.id}`, state: screens.screen.view === v.id ? 'sel' : '' }));
    }
  });
  const word = $derived({ groups: 'Group', sequences: 'Sequence', phasers: 'Phaser', views: 'View' }[kind]);
  const columns = $derived(settings.columns === undefined || settings.columns === 'auto' ? 0 : Number(settings.columns));

  function tap(id: number, empty: boolean) {
    // An empty View slot with nothing typed stores this screen there, as Store + tap would.
    if (kind === 'views' && empty && !ui.line.trim()) { screens.popup = { kind: 'store', id }; return; }
    ui.object(`${word} ${id}`, empty ? () => {} : undefined);
  }
</script>

<Pool title={word} bare {tiles} {columns} minSlots={16} showEmpty={settings.empty !== false} onTap={tap} />
