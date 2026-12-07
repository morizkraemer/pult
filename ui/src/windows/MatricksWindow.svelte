<script lang="ts">
  // MA3 MAtricks on the selection (board "10 MAtricks and Align"): Blocks,
  // Groups, Wings, Interleave, Shuffle, Align, Prev/All/Next, and a preview
  // of the selection with each fixture's Next step and fan weight.
  import { engine } from '../lib/engine.svelte';
  import { ALIGNS, AXES, activeOf, positionsOf, stepOfUnit, units, weight } from '../lib/matricks';
  import { NO_MATRICKS, type Align, type Axis, type Matricks } from '../lib/types';

  const prog = $derived(engine.snap?.state.programmer);
  const m = $derived<Matricks>({ ...NO_MATRICKS, ...(prog?.matricks ?? {}) });
  const sel = $derived(prog?.selection ?? []);
  const step = $derived(prog?.step ?? null);
  const steps = $derived(engine.snap?.selection?.steps ?? sel.length);

  type Key = 'blocks' | 'groups' | 'wings' | 'interleave';
  const ROWS: { key: Key; name: string; info: string }[] = [
    { key: 'blocks', name: 'Blocks', info: 'neighbours that act as one' },
    { key: 'groups', name: 'Groups', info: 'the fan restarts every n' },
    { key: 'wings', name: 'Wings', info: 'mirror the fan n times' },
    { key: 'interleave', name: 'Interleave', info: 'Next takes every n-th' },
  ];
  const set = (patch: Partial<Matricks>) => engine.fire({ cmd: 'set_matricks', matricks: { ...m, ...patch } });
  const bump = (k: Key, d: number) => { const v = Math.max(0, Math.min(99, (m[k] <= 1 ? 1 : m[k]) + d)); set({ [k]: v <= 1 ? 0 : v }); };
  const seed = () => 1 + Math.floor(Math.random() * 0x7ffffffe);

  // Preview: the selection in MAtricks order (grid lines, Shuffle), the
  // step each fixture is in, and its fan weight among the active ones.
  const cells = $derived<[number, number][]>(engine.snap?.selection?.grid?.map(([, x, y]) => [x, y] as [number, number]) ?? sel.map((_, k) => [k, 0] as [number, number]));
  const preview = $derived.by(() => {
    const us = units(m, cells);
    const all = activeOf(m, us, null);
    const act = activeOf(m, us, step);
    const pos = positionsOf(m, act.map((i) => us[i]));
    const t = new Map(act.map((i, j) => [i, pos[j]]));
    return all.map((i) => ({ id: sel[i], step: stepOfUnit(m, us[i]), on: t.has(i), w: t.has(i) ? (m.align === 'off' ? t.get(i)! : weight(m.align, t.get(i)!)) : 0 }));
  });
</script>

<div class="mx">
  <div class="ctl">
    {#each ROWS as r}
      <div class="row">
        <div class="tile lab"><span class="n">{r.name.toUpperCase()}</span><span class="l">{r.info}</span></div>
        <button type="button" class="k" onclick={() => bump(r.key, -1)} aria-label="Less {r.name}">−</button>
        <div class="tile c m val" class:sel={m[r.key] > 1}>{m[r.key] > 1 ? m[r.key] : 'Off'}</div>
        <button type="button" class="k" onclick={() => bump(r.key, 1)} aria-label="More {r.name}">+</button>
      </div>
    {/each}
    <div class="row3">
      <button type="button" class="tile c" class:sel={m.shuffle !== 0} onclick={() => set({ shuffle: m.shuffle ? 0 : seed() })}>{m.shuffle ? 'Shuffle on' : 'Shuffle'}</button>
      <button type="button" class="tile c" disabled={!m.shuffle} onclick={() => set({ shuffle: seed() })}>Reshuffle</button>
      <button type="button" class="tile c" onclick={() => set({ ...NO_MATRICKS })}>Reset</button>
    </div>
    <div class="lbl">Count along the selection grid</div>
    <div class="row3">
      {#each AXES as a}
        <button type="button" class="tile c" class:sel={m.axis === a.id} onclick={() => set({ axis: a.id as Axis })}>{a.name}</button>
      {/each}
    </div>
    <div class="lbl">Align: how far each fixture moves when you turn an encoder</div>
    <div class="row5">
      {#each ALIGNS as a}
        <button type="button" class="tile c al" class:sel={m.align === a.id} onclick={() => set({ align: a.id as Align })}><span class="m sym">{a.sym}</span><span class="an">{a.name}</span></button>
      {/each}
    </div>
    <div class="lbl">Step through {#if steps}<span class="dim">· {step === null ? 'all' : `step ${step + 1} of ${steps}`}</span>{/if}</div>
    <div class="row3">
      <button type="button" class="k" onclick={() => engine.fire({ cmd: 'select_prev' })}>Prev</button>
      <button type="button" class="k" class:go={step === null} onclick={() => engine.fire({ cmd: 'select_all' })}>All</button>
      <button type="button" class="k" onclick={() => engine.fire({ cmd: 'select_next' })}>Next</button>
    </div>
  </div>
  <div class="pv">
    <div class="lbl">Selection preview · bar = fan weight{m.align === 'off' ? ' (At x Thru y)' : ' (Align)'}, number below = Next step</div>
    {#if !sel.length}<div class="dim empty">Select fixtures to see how MAtricks split them.</div>{/if}
    <div class="bars">
      {#each preview as f, k (k)}
        <div class="fx" class:off={!f.on}>
          <div class="bar"><div class="fill" style="height:{Math.round(f.w * 100)}%"></div></div>
          <div class="m id">{f.id}</div>
          <div class="m dim st">{f.step + 1}</div>
        </div>
      {/each}
    </div>
  </div>
</div>

<style>
  .mx { height: 100%; display: flex; gap: 2px; min-height: 0; overflow: auto; flex-wrap: wrap; align-content: flex-start; }
  .ctl { flex: 1 1 330px; max-width: 460px; display: flex; flex-direction: column; gap: 2px; padding: 3px; }
  .row { display: flex; gap: 2px; }
  .lab { flex: 1; height: 50px; min-width: 0; }
  .val { width: 56px; height: 50px; font-size: 16px; }
  .k { width: 50px; height: 50px; background: #1b1b1b; border: 1px solid #333; color: #d6d6d6; border-radius: 2px; font-size: 16px; }
  .k.go { border-color: var(--sel); color: var(--sel); }
  .row3 { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 2px; }
  .row3 > * { height: 50px; width: auto; }
  .row5 { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 2px; }
  .al { height: 52px; flex-direction: column; justify-content: center; gap: 2px; }
  .sym { font-size: 15px; }
  .an { font-size: 10px; }
  .lbl { font-size: 10px; color: var(--dim); text-transform: uppercase; letter-spacing: .04em; padding: 8px 4px 2px; }
  .pv { flex: 1 1 220px; min-width: 0; padding: 3px 8px; }
  .bars { display: grid; grid-template-columns: repeat(auto-fill, minmax(34px, 1fr)); gap: 4px; }
  .fx { display: flex; flex-direction: column; gap: 2px; }
  .bar { height: 64px; background: #161616; border: 1px solid #2a2a2a; position: relative; }
  .fill { position: absolute; left: 0; right: 0; bottom: 0; background: #e58b7f; }
  .id { font-size: 11px; text-align: center; color: var(--sel); }
  .st { font-size: 10px; text-align: center; }
  .fx.off .id { color: #5a5a5a; }
  .fx.off .fill { background: #333; }
  .empty { padding: 10px 4px; }
</style>
