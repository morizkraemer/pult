<script lang="ts">
  // Groups, Sequences and Views pools. A tap with an empty command
  // line does the pool's default action; with Store, Assign … typed it
  // completes the command (ui.object), as on MA3.
  import { findLook } from '../lib/appearance';
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { screens } from '../lib/screen.svelte';
  import type { PoolHead, WindowSettings } from '../lib/layout';
  import type { Tile } from '../lib/types';
  import Pool from '../components/Pool.svelte';
  import { readLayouts } from '../lib/layouts';
  import type { SwipeTarget } from '../lib/swipey.svelte';
  import { openExecutor } from '../lib/executorPopup';
  import { recook } from '../lib/recook.svelte';
  import { windowDef } from './registry';

  let { kind, settings = {}, head }: { kind: 'groups' | 'sequences' | 'views' | 'layouts'; settings?: WindowSettings; head?: PoolHead } = $props();

  const show = $derived(engine.show);
  const prog = $derived(engine.snap?.state.programmer);
  const running = $derived(new Set(engine.snap?.playbacks.filter((p) => !p.releasing).map((p) => p.sequence) ?? []));

  const tiles = $derived.by<Tile[]>(() => {
    switch (kind) {
      case 'groups': return (show?.groups ?? []).map((g) => ({ id: g.id, label: g.name, look: findLook(show, g.appearance), cols: [String(g.fixtures.length), fxRange(g.fixtures)], state: prog?.sources?.some((s) => 'group' in s && s.group === g.id) ? 'sel' : '' }));
      case 'sequences': return (show?.sequences ?? []).map((s) => ({ id: s.id, label: s.name, look: findLook(show, s.appearance), cols: seqCols(s.id, s.cues.length), state: ui.selectedSequence === s.id ? 'sel' : running.has(s.id) ? 'run' : '', cls: (ui.selectedSequence === s.id && running.has(s.id) ? 'run ' : '') + (recook.staleSeq(s.id) ? 'ood' : '') }));
      case 'layouts': {
        const ls = readLayouts(show?.ui);
        // Lit = shown in a Layout view here: its fixed layout, or the selected one (else the first).
        const sel = ls.some((l) => l.id === screens.selLayout) ? screens.selLayout : ls[0]?.id;
        const shown = new Set(screens.screen.windows.filter((w) => w.type === 'layout').map((w) => (typeof w.settings?.layout === 'number' ? w.settings.layout : sel)));
        return ls.map((l) => ({ id: l.id, label: l.name, look: findLook(show, l.appearance), cols: [String(l.items.length)], state: shown.has(l.id) ? 'sel' : '' }));
      }
      case 'views': return screens.views.map((v) => ({ id: v.id, label: v.name || `View ${v.id}`, look: findLook(show, v.appearance), cols: [String(v.windows.length), v.windows.map((w) => windowDef(w.type)?.name ?? w.type).join(', ')], state: screens.screen.view === v.id ? 'sel' : '', ...(v.lock ? { locked: true } : {}) }));
    }
  });
  // List display columns (window setting Display = List).
  const colNames = $derived({ groups: ['Fixtures', 'Which'], sequences: ['Cues', 'Running', 'Executor'], views: ['Windows', 'Which'], layouts: ['Elements'] }[kind]);
  function seqCols(id: number, cues: number): string[] {
    const pb = engine.snap?.playbacks.find((p) => p.sequence === id && !p.releasing);
    const page = engine.snap?.state.page ?? 1;
    const execs = (show?.executors ?? []).filter((e) => typeof e.assignment === 'object' && 'sequence' in e.assignment && e.assignment.sequence === id);
    const e = execs.find((x) => x.page === page) ?? execs[0];
    return [String(cues), pb ? `Cue ${pb.cue_number}${pb.cue_name ? ' ' + pb.cue_name : ''}` : '', e ? `${e.page}.${e.slot}` : ''];
  }
  /** "1 Thru 4 + 7" style fixture list, short. */
  function fxRange(ids: (number | string)[]): string {
    const parts: string[] = [];
    let i = 0;
    while (i < ids.length) {
      let j = i;
      while (j + 1 < ids.length && typeof ids[j] === 'number' && ids[j + 1] === (ids[j] as number) + 1) j++;
      parts.push(j > i ? `${ids[i]} Thru ${ids[j]}` : String(ids[i]));
      i = j + 1;
    }
    return parts.join(' + ');
  }
  const word = $derived({ groups: 'Group', sequences: 'Sequence', views: 'View', layouts: 'Layout' }[kind]);
  const columns = $derived(settings.columns === undefined || settings.columns === 'auto' ? 0 : Number(settings.columns));

  // Swipey: what each keyword means for this pool's objects.
  function swipe(t: Tile, empty: boolean): SwipeTarget {
    const words = `${word} ${t.id}`;
    const base = { words, name: t.label, empty };
    switch (kind) {
      case 'groups': {
        const used = prog?.sources?.some((s) => 'group' in s && s.group === t.id);
        return { ...base, assignable: true, noMove: used ? 'clear the programmer first' : undefined };
      }
      case 'sequences': {
        const execs = (show?.executors ?? []).filter((e) => typeof e.assignment === 'object' && 'sequence' in e.assignment && e.assignment.sequence === t.id);
        const page = engine.snap?.state.page ?? 1;
        const e = execs.find((x) => x.page === page) ?? execs[0];
        return { ...base, assignable: true, noMove: running.has(t.id) ? 'it is running' : undefined,
          // Edit: select it; the sequence sheet and tracking sheet follow the selected sequence.
          edit: () => { ui.selectSequence(t.id); ui.echo = { text: `${words} selected: the Sequence sheet shows it`, error: false }; },
          settings: e ? () => openExecutor(e.id) : undefined };
      }
      case 'views': {
        const view = () => { screens.popup = { kind: 'view', id: t.id }; };
        return { ...base, assignable: true, edit: view, settings: view, noMove: screens.isLocked(t.id) ? 'it is locked' : undefined };
      }
      case 'layouts':
        return { ...base, assignable: true };
    }
  }

  function tap(id: number, empty: boolean) {
    // An empty View slot with nothing typed stores this screen there, as Store + tap would.
    if (kind === 'views' && empty && !ui.line.trim()) { screens.popup = { kind: 'store', id }; return; }
    // A locked view (MA3 Lock) ignores a Delete left armed: the tap just recalls it.
    if (kind === 'views' && screens.isLocked(id) && /^del/i.test(ui.line.trim()) && !/\d/.test(ui.line)) {
      ui.line = '';
      try { screens.recall(id); ui.echo = { text: `View ${id} is locked: Delete dropped, switched to it`, error: false }; }
      catch (e) { ui.echo = { text: (e as Error).message, error: true }; }
      return;
    }
    ui.object(`${word} ${id}`, empty ? () => {} : undefined);
  }
</script>

<Pool title={word} bare {head} {tiles} {columns} minSlots={16} showEmpty={settings.empty !== false} onTap={tap} {swipe} {colNames} />
