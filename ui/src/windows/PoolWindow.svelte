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
  import { POOLS } from '../lib/pools';
  import { readLayouts } from '../lib/layouts';
  import type { SwipeTarget } from '../lib/swipey.svelte';
  import { openExecutor } from '../lib/executorPopup';
  import { recook } from '../lib/recook.svelte';
  import { windowDef } from './registry';
  import { sequenceAction, type PoolAction } from '../lib/poolAction';
  import { cueNum } from '../lib/execDisplay';

  const POOL_OF = { groups: 'group', sequences: 'sequence', views: 'view', layouts: 'layout' } as const;
  let { kind, settings = {}, head }: { kind: 'groups' | 'sequences' | 'views' | 'layouts'; settings?: WindowSettings; head?: PoolHead } = $props();

  const show = $derived(engine.show);
  const sources = $derived(engine.programmer?.sources);
  // Which cue each running sequence is in, as text: a fade under way moves
  // the playbacks all the time, but changes nothing here.
  const playing = $derived(kind === 'sequences' ? JSON.stringify(engine.playbacks.filter((p) => !p.releasing).map((p) => [p.sequence, `Cue ${cueNum(p.cue_number)}${p.cue_name ? ' ' + p.cue_name : ''}`])) : '[]');
  const running = $derived(new Map(JSON.parse(playing) as [number, string][]));
  const page = $derived(engine.snap?.state.page ?? 1);

  const tiles = $derived.by<Tile[]>(() => {
    switch (kind) {
      case 'groups': return (show?.groups ?? []).map((g) => ({ id: g.id, label: g.name, look: findLook(show, g.appearance), cols: [String(g.fixtures.length), fxRange(g.fixtures)], state: sources?.some((s) => 'group' in s && s.group === g.id) ? 'sel' : '' }));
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
    const execs = (show?.executors ?? []).filter((e) => typeof e.assignment === 'object' && 'sequence' in e.assignment && e.assignment.sequence === id);
    const e = execs.find((x) => x.page === page) ?? execs[0];
    return [String(cues), running.get(id) ?? '', e ? `${e.page}.${e.slot}` : ''];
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
  const word = $derived(POOLS[POOL_OF[kind]].word);
  const columns = $derived(settings.columns === undefined || settings.columns === 'auto' ? 0 : Number(settings.columns));

  // Swipey: what each keyword means for this pool's objects.
  function swipe(t: Tile, empty: boolean): SwipeTarget {
    const words = `${word} ${t.id}`;
    const base = { words, name: t.label, empty, edit: POOLS[POOL_OF[kind]].edit };
    switch (kind) {
      case 'groups': {
        const used = sources?.some((s) => 'group' in s && s.group === t.id);
        return { ...base, assignable: true, noMove: used ? 'clear the programmer first' : undefined };
      }
      case 'sequences': {
        const execs = (show?.executors ?? []).filter((e) => typeof e.assignment === 'object' && 'sequence' in e.assignment && e.assignment.sequence === t.id);
        const e = execs.find((x) => x.page === page) ?? execs[0];
        return { ...base, assignable: true, noMove: running.has(t.id) ? 'it is running' : undefined,
          settings: e ? () => openExecutor(e.id) : undefined };
      }
      case 'views': {
        const view = () => { screens.popup = { kind: 'view', id: t.id }; };
        return { ...base, assignable: true, settings: view, noMove: screens.isLocked(t.id) ? 'it is locked' : undefined };
      }
      case 'layouts':
        return { ...base, assignable: true };
    }
  }

  const tap = (id: number, empty: boolean) => ui.poolTap(POOL_OF[kind], id, empty);

  // Pool action (window setting): what a tap does instead of the pool's default.
  function act(id: number, a: PoolAction, at: DOMRect, on: boolean) {
    if (kind === 'groups') engine.fire({ cmd: 'select_group', group: id, mode: 'toggle' });
    else if (kind === 'sequences') sequenceAction(id, a, at, on);
  }
</script>

<Pool title={word} bare {head} {tiles} {columns} minSlots={16} showEmpty={settings.empty !== false} onTap={tap} {act} {swipe} {colNames} />
