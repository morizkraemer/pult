<script lang="ts">
  // MA3 Menu > Show Creator > Partial Show Read, as one Menu page: left the
  // other show's pools (tap to pick; what a pick uses comes along in purple),
  // right where each object lands here. Fixtures match by Fixture ID; values
  // of fixtures this show lacks are left out. One Oops undoes the read
  // (MA3 cannot undo a PSR).
  import { engine } from '../lib/engine.svelte';
  import Window from '../components/Window.svelte';
  import { psrSource } from '../lib/psrSource.svelte';
  import { PSR_POOLS, TAKEN_NAMES, along, canMerge, fixtureLandings, fixtureObjects, keyOf, lacking, landings, leftBehind, readEdit, slotName, type PsrPool, type ScanObject, type Taken } from '../lib/psr';
  import { PRESET_POOLS } from '../lib/types';

  const scan = $derived(psrSource.scan);
  const show = $derived(engine.show);
  let picked = $state(new Set<string>());
  let left = $state(new Set<string>());
  let dflt = $state<Taken>('next');
  let modes = $state<Record<string, Taken>>({});
  let tab = $state<PsrPool>('preset');
  let msg = $state<{ text: string; error: boolean } | null>(null);
  let busy = $state(false);

  const come = $derived(scan ? along(scan, picked, left) : new Set<string>());
  const behind = $derived(scan ? leftBehind(scan, picked, left) : new Set<string>());
  const land = $derived(scan && show ? landings(scan, show, picked, come, dflt, modes) : []);
  const fxLand = $derived(scan && show ? fixtureLandings(scan, show, picked) : []);
  const reads = $derived(land.filter((l) => !l.same).length + fxLand.length);
  const objs = $derived(scan && show ? [...fixtureObjects(scan, show), ...scan.objects] : []);
  const inTab = $derived(objs.filter((o) => o.pool === tab));
  const count = (p: PsrPool) => objs.filter((o) => o.pool === p).length;
  const pickedIn = (p: PsrPool) => objs.filter((o) => o.pool === p && (picked.has(keyOf(o)) || come.has(keyOf(o)))).length;
  // Presets: one row per preset pool, as the Presets pools.
  const presetPools = $derived(PRESET_POOLS.map((p) => ({ ...p, objs: inTab.filter((o) => (o.preset_pool ?? 21) === p.pool) })).filter((p) => p.objs.length));

  function tap(o: ScanObject) {
    const k = keyOf(o);
    const p = new Set(picked), l = new Set(left);
    if (p.has(k)) p.delete(k);
    else if (come.has(k)) l.add(k); // a purple one stays behind
    else if (l.has(k)) l.delete(k); // and comes back
    else p.add(k);
    picked = p; left = l;
  }
  function all() {
    const p = new Set(picked);
    const every = inTab.every((o) => p.has(keyOf(o)));
    for (const o of inTab) { if (every) p.delete(keyOf(o)); else p.add(keyOf(o)); }
    picked = p;
  }
  function cycle(o: ScanObject) {
    const opts: Taken[] = canMerge(o.pool) ? ['next', 'overwrite', 'merge'] : ['next', 'overwrite'];
    const k = keyOf(o);
    const cur = modes[k] ?? (dflt === 'merge' && !canMerge(o.pool) ? 'overwrite' : dflt);
    modes = { ...modes, [k]: opts[(opts.indexOf(cur) + 1) % opts.length] };
  }
  const look = (o: ScanObject) => picked.has(keyOf(o)) ? 'sel' : come.has(keyOf(o)) ? 'along' : left.has(keyOf(o)) ? 'left' : '';
  const word: Record<PsrPool, string> = { fixture: 'Fixture', group: 'Group', preset: 'Preset', sequence: 'Sequence', matricks: 'MAtricks', shape: 'Shape', appearance: 'Appearance' };
  const objName = (k: string) => {
    const o = scan?.objects.find((x) => keyOf(x) === k);
    return o ? `${word[o.pool]} ${slotName(o)}` : k;
  };

  async function read() {
    if (!scan || !reads || busy) return;
    busy = true;
    try {
      const r = await engine.send({ cmd: 'edit', ...readEdit(psrSource.file, land, fxLand) } as never) as { read: number; left_out: string[]; unpatched: number[] };
      const out = (r.unpatched.length ? ` ${r.unpatched.length} fixture${r.unpatched.length === 1 ? '' : 's'} came unpatched (address taken).` : '')
        + (r.left_out.length ? ` Values of ${r.left_out.length} fixture${r.left_out.length === 1 ? '' : 's'} this show lacks were left out.` : '');
      msg = { text: `Read ${r.read} object${r.read === 1 ? '' : 's'} from ${scan.name}.${out} Oops undoes it.`, error: false };
      picked = new Set(); left = new Set(); modes = {};
      await psrSource.rescan();
    } catch (e) { msg = { text: (e as Error).message, error: true }; }
    busy = false;
  }
  const ids = (l: string[]) => (l.length > 8 ? `${l.slice(0, 8).join(', ')} …` : l.join(', '));
</script>

{#snippet grid(objs: ScanObject[])}
  <div class="grid">
    {#each objs as o (keyOf(o))}
      {@const s = look(o)}
      <button type="button" class="tile {s === 'sel' ? 'sel' : s}" onclick={() => tap(o)}>
        <span class="n">{slotName(o)}{#if o.same}<span class="eq" title="Same in this show">=</span>{/if}</span><span class="l">{o.name || '—'}</span>
      </button>
    {/each}
  </div>
{/snippet}

{#if scan}
<div class="page">
  <Window title="From {scan.name}" info={psrSource.label} style="flex:1.3">
    {#snippet right()}<button type="button" class="tile c xs" onclick={() => psrSource.close()}>Close</button>{/snippet}
    <div class="fx" class:warn={scan.missing.length}>
      <b>Fixtures</b>
      <span>{scan.matched} of {scan.fixtures} match by Fixture ID.</span>
      {#if scan.missing.length}<span class="err">{scan.missing.length} not in this show, their values are left out unless you pick them in Fixtures: <span class="m">{ids(scan.missing)}</span></span>{/if}
      {#if scan.other_type.length}<span class="dim">{scan.other_type.length} are another type here (values apply by attribute): <span class="m">{ids(scan.other_type)}</span></span>{/if}
    </div>
    <div class="tabs">
      {#each PSR_POOLS as p}
        <button type="button" class="tab" class:on={tab === p.pool} disabled={!count(p.pool)} onclick={() => (tab = p.pool)}>
          {p.name} <span class="dim">{count(p.pool)}</span>{#if pickedIn(p.pool)}<span class="badge">{pickedIn(p.pool)}</span>{/if}
        </button>
      {/each}
      <span style="flex:1"></span>
      <button type="button" class="tile c xs" disabled={!inTab.length} onclick={all}>{inTab.length && inTab.every((o) => picked.has(keyOf(o))) ? 'None' : 'All'}</button>
    </div>
    {#if tab === 'preset'}
      {#each presetPools as p}
        <div class="ph">{p.pool} {p.name}</div>
        {@render grid(p.objs)}
      {/each}
    {:else}
      {@render grid(inTab)}
    {/if}
    <div class="legend dim"><span class="sw sel"></span>picked <span class="sw along"></span>used by a pick, comes along (tap to leave it) <span class="sw left"></span>left behind <span class="eq">=</span> same in this show, cues use this show's (fixtures: this show has that ID, a read copy gets the next free one)</div>
  </Window>

  <Window title="Into {show?.name ?? ''}" info="{reads} to read" style="flex:1">
    {#snippet right()}<button type="button" class="tile c sel go" disabled={!reads || busy} onclick={read}>Read {reads} object{reads === 1 ? '' : 's'}</button>{/snippet}
    {#if msg}<div class="msg {msg.error ? 'err' : 'pb'}">{msg.text}</div>{/if}
    <div class="opts">
      <span class="dim">Slot taken here:</span>
      {#each Object.keys(TAKEN_NAMES) as t}
        <button type="button" class="tile c seg" class:sel={dflt === t} onclick={() => { dflt = t as Taken; modes = {}; }}>{TAKEN_NAMES[t as Taken]}</button>
      {/each}
    </div>
    <table>
      <thead><tr><th>Object</th><th>Name</th><th>At</th><th>Here now</th><th class="act">If taken</th></tr></thead>
      <tbody>
        {#each fxLand as f (f.fx.id)}
          <tr>
            <td class="m">Fixture {f.fx.id}</td>
            <td>{f.fx.name} <span class="dim">{f.fx.fixture_type}</span></td>
            <td class="m" class:yl={f.to !== f.fx.id}>{f.to}</td>
            <td class={f.taken === undefined ? 'pb' : 'dim'}>{f.taken === undefined ? 'free' : f.taken || '—'}</td>
            <td class="act m {f.patched ? 'dim' : 'yl'}">{f.fx.patch ? (f.patched ? `DMX ${f.fx.patch.universe}.${f.fx.patch.address}` : `unpatched (DMX ${f.fx.patch.universe}.${f.fx.patch.address} taken)`) : 'unpatched'}</td>
          </tr>
        {/each}
        {#each land as l (keyOf(l.obj))}
          <tr class:alg={l.along} class:same={l.same}>
            <td class="m">{word[l.obj.pool]} {slotName(l.obj)}</td>
            <td>{l.obj.name || '—'}{#if !l.same && show}{@const lk = lacking(l.obj, show, fxLand)}{#if lk.missing}<div class="lack">{lk.missing === lk.total ? `none of its ${lk.total} fixtures are here: reads empty` : `${lk.missing} of ${lk.total} fixtures not here`}. Pick them in Fixtures.</div>{/if}{/if}</td>
            <td class="m" class:yl={l.to !== l.obj.slot}>{slotName(l.obj, l.to)}</td>
            {#if l.same}<td class="dim">{l.taken || '—'}</td><td class="act pb">Same here, kept</td>
            {:else if l.taken === undefined}<td class="pb">free</td><td></td>
            {:else}<td class="dim">{l.taken || '—'}</td><td class="act"><button type="button" class="tile c mode" class:ow={l.mode !== 'next'} onclick={() => cycle(l.obj)}>{TAKEN_NAMES[l.mode ?? 'next']}</button></td>{/if}
          </tr>
        {/each}
        {#if !land.length && !fxLand.length}
          <tr><td colspan="5" class="dim">Tap objects on the left to pick them.</td></tr>
        {/if}
      </tbody>
    </table>
    {#if behind.size}
      <p class="note dim">Left behind: {[...behind].map(objName).join(', ')}. Cues use this show's object in the same slot; with none there, that line is dropped.</p>
    {/if}

  </Window>
</div>
{/if}

<style>
  .page { flex: 1; min-height: 0; display: flex; gap: 2px; }
  .fx { display: flex; flex-wrap: wrap; gap: 4px 12px; padding: 8px 10px; font-size: 12px; border-bottom: 1px solid var(--line); }
  .tabs { display: flex; align-items: center; gap: 2px; padding: 3px; overflow-x: auto; }
  .tab { height: 34px; background: transparent; border: 0; border-bottom: 2px solid transparent; color: #a8a8a8; padding: 0 10px; white-space: nowrap; flex: none; }
  .tab.on { color: var(--sel); border-bottom-color: var(--sel); }
  .tab:disabled { opacity: .35; }
  .badge { margin-left: 6px; background: var(--sel-bg); color: var(--sel); border: 1px solid var(--sel-line); border-radius: 8px; padding: 0 5px; font-size: 10px; }
  .ph { font-size: 11px; color: var(--dim); padding: 6px 4px 2px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(84px, 1fr)); gap: 2px; padding: 0 3px 3px; }
  .grid .tile { height: 52px; }
  .tile.along { border-color: #6a4f93; color: var(--phaser); background: #2a2138; }
  .tile.left { border: 1px dashed #6a4f93; color: var(--dim); }
  .legend { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; padding: 8px 6px; font-size: 11px; }
  .sw { display: inline-block; width: 12px; height: 12px; border: 1px solid; margin-left: 8px; }
  .sw.sel { background: var(--sel-bg); border-color: var(--sel-line); }
  .sw.along { background: #2a2138; border-color: #6a4f93; }
  .sw.left { border: 1px dashed #6a4f93; }
  .opts { display: flex; align-items: center; gap: 2px; padding: 3px 3px 3px 10px; font-size: 12px; flex-wrap: wrap; }
  .opts .dim { margin-right: 8px; }
  .seg { height: 36px; width: 92px; }
  .xs { height: 28px; font-size: 11px; padding: 0 8px; }
  tr.alg td { color: var(--phaser); }
  tr.same td { opacity: .6; }
  .lack { color: var(--warn); font-size: 11px; }
  .act { text-align: right; }
  .mode { height: 32px; width: 100px; display: inline-flex; }
  .mode.ow { border-color: #7a5a2a; color: #e0a25a; }
  .note { padding: 6px 10px; font-size: 12px; margin: 0; }
  .go { height: 30px; padding: 0 14px; font-size: 12px; }
  .go:disabled { opacity: .4; }
  .msg { padding: 8px 10px; font-size: 12px; border-bottom: 1px solid var(--line); }
  .eq { margin-left: 6px; color: var(--run); font-weight: 600; }
  @media (max-width: 900px) { .page { flex-direction: column; overflow: auto; } }
</style>
