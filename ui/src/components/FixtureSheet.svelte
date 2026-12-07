<script lang="ts">
  import { engine } from '../lib/engine.svelte';
  import { fixtureAttributes, orderAttributes, pct, programmerAttributes, SHORT } from '../lib/attributes';

  const show = $derived(engine.show);
  const snap = $derived(engine.snap);
  const selection = $derived(new Set(snap?.state.programmer.selection ?? []));
  const prog = $derived(show && snap ? programmerAttributes(show, snap.state.programmer.lines, snap.state.programmer.values) : new Map());
  const columns = $derived(show ? orderAttributes(show.fixtures.flatMap((f) => fixtureAttributes(show, f.id))) : []);
  const has = $derived(new Map((show?.fixtures ?? []).map((f) => [f.id, new Set(fixtureAttributes(show!, f.id))])));

  function tap(id: number) {
    const sel = snap?.state.programmer.selection ?? [];
    engine.fire({ cmd: 'select', fixtures: sel.includes(id) ? sel.filter((x) => x !== id) : [...sel, id] });
  }
  function cls(id: number, a: string) {
    if (!has.get(id)?.has(a)) return '';
    if (prog.get(id)?.has(a)) return 'pg';
    const v = snap?.fixtures?.[id]?.[a];
    return v !== undefined && v > 0 ? 'pb' : 'dim';
  }
</script>

<table class="m">
  <thead><tr><th>FID</th><th class="sans">Name</th>{#each columns as a}<th>{SHORT[a] ?? a}</th>{/each}</tr></thead>
  <tbody>
    {#each show?.fixtures ?? [] as f (f.id)}
      <tr class={selection.has(f.id) ? 'hl' : ''} onclick={() => tap(f.id)}>
        <td class={selection.has(f.id) ? 'yl' : 'dim'}>{f.id}</td>
        <td class="sans {selection.has(f.id) ? 'yl' : ''}">{f.name}</td>
        {#each columns as a}<td class={cls(f.id, a)}>{has.get(f.id)?.has(a) ? pct(snap?.fixtures?.[f.id]?.[a]) : ''}</td>{/each}
      </tr>
    {/each}
  </tbody>
</table>

<style>
  .sans { font-family: system-ui, sans-serif; }
  tr { cursor: pointer; }
  td { padding: 7px 6px; }
</style>
