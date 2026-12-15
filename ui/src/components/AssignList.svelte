<script lang="ts">
  // What an executor can hold, as Pult's dropdown with tabs (Sequences,
  // Masters, Groups, Speed). Used by Setup mode on an empty slot and by the
  // Holds row of Executor settings. Typing filters inside the tab.
  import { untrack } from 'svelte';
  import { engine } from '../lib/engine.svelte';
  import { SPEED_MASTERS } from '../lib/executors';
  import type { Assignment } from '../lib/types';
  import Dropdown from './Dropdown.svelte';

  let { at, title, current = null, execId = null, spread = null, onpick, onclose }: {
    at: DOMRect; title: string; current?: Assignment | null; execId?: number | null; spread?: { name: string; a: Assignment } | null;
    onpick: (a: Assignment) => void; onclose: () => void;
  } = $props();

  const TABS = [{ id: 'seq', label: 'Sequences' }, { id: 'master', label: 'Masters' }, { id: 'group', label: 'Groups' }, { id: 'speed', label: 'Speed' }];
  type Row = { words: string; no: string; name: string; on: boolean; a: Assignment; t: string };
  const key = (a: Assignment | null) => JSON.stringify(a);
  const rows = $derived.by(() => {
    const sh = engine.show;
    const out: Row[] = [];
    if (!sh) return out;
    const add = (r: Omit<Row, 'on'>) => out.push({ ...r, on: key(r.a) === key(current) });
    // Spread: the sequence of the executor right above / below, first.
    if (spread) add({ words: 'spread', no: '↕', name: `Spread ${spread.name} here`, a: spread.a, t: 'seq' });
    for (const s of sh.sequences) add({ words: `s${s.id}`, no: String(s.id), name: s.name || `Sequence ${s.id}`, a: { sequence: s.id }, t: 'seq' });
    add({ words: 'gm', no: 'GM', name: 'Grand master', a: 'grand_master', t: 'master' });
    if (!sh.executors.some((x) => x.assignment === 'rate_master' && x.id !== execId)) add({ words: 'rm', no: 'RM', name: 'Rate master', a: 'rate_master', t: 'master' });
    for (const g of sh.groups) add({ words: `g${g.id}`, no: String(g.id), name: g.name || `Group ${g.id}`, a: { group_master: g.id }, t: 'group' });
    for (let n = 1; n <= SPEED_MASTERS; n++) add({ words: `sp${n}`, no: `3.${n}`, name: `Speed master ${n}`, a: { speed_master: n }, t: 'speed' });
    return out;
  });
  // Open on the tab of what it holds now.
  let tab = $state(untrack(() => rows.find((r) => r.on)?.t ?? 'seq'));
  let filter = $state('');
  const shown = $derived.by(() => {
    const f = filter.trim().toLowerCase();
    const inTab = rows.filter((r) => r.t === tab);
    return f ? inTab.filter((r) => r.no.toLowerCase().startsWith(f) || r.name.toLowerCase().includes(f)) : inTab;
  });
</script>

<Dropdown {at} {title} bind:filter tabs={TABS} bind:tab focus={false}
  choices={shown.map(({ words, no, name, on }) => ({ words, no, name, on }))}
  onpick={(w) => { const r = rows.find((x) => x.words === w); if (r) onpick(r.a); onclose(); }} {onclose} />
