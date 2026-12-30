<script lang="ts">
  // MA3 Menu > DMX Protocols: what Pult sends, from which network card, and one route per
  // universe. A switch acts at once; a route is edited in its own step and sent with Save.
  // Every change is one set_output edit, so Oops undoes it. The big switch belongs to this
  // pultd, not to the show.
  import '../center.css';
  import Icon from '../components/Icon.svelte';
  import SetCell from '../components/SetCell.svelte';
  import { engine } from '../lib/engine.svelte';
  import { outputSwitch } from '../lib/outputSwitch.svelte';
  import { scrollbar } from '../lib/scrollbar';
  import type { Show } from '../lib/types';

  // Prototype: ?out=a routes by universe, ?out=b routes by the node they go to.
  const by = new URLSearchParams(location.search).get('out') === 'b' ? 'node' : 'universe';

  type Output = Show['output'];
  type Kind = 'artnet' | 'sacn';
  type Route = { kind: Kind; i: number; on: boolean; universe: number; to: string; what: string };
  /** A route while it is edited: both protocols' fields, so switching keeps what was typed. */
  type Draft = { kind: Kind; universe: number; to: string; net: number; sub: number; uni: number; sacn: number; priority: number };
  type Iface = { name: string; ip: string; loopback: boolean };

  const out = $derived(engine.show?.output ?? { artnet: [], sacn: [] });
  const stats = $derived(engine.connected ? engine.snap?.output : undefined);
  const ov = $derived(stats?.overrides);
  let error = $state('');

  // `enabled` is left out of the show when true.
  const lit = (x: { enabled?: boolean }) => x.enabled !== false;
  const kindOn = (k: Kind) => out[`${k}_enabled`] !== false;
  const NAME: Record<Kind, string> = { artnet: 'Art-Net', sacn: 'sACN' };
  const routes = $derived<Route[]>([
    ...out.artnet.map((r, i) => ({ kind: 'artnet' as const, i, on: lit(r), universe: r.universe, to: r.destination, what: `Art-Net ${r.port_address >> 8}.${(r.port_address >> 4) & 15}.${r.port_address & 15}` })),
    ...(out.sacn ?? []).map((r, i) => ({ kind: 'sacn' as const, i, on: lit(r), universe: r.universe, to: r.destination ?? 'Multicast', what: `sACN ${r.sacn_universe}` })),
  ].sort((a, b) => a.universe - b.universe));
  const live = (r: Route) => r.on && kindOn(r.kind);
  const nodes = $derived([...new Set(routes.map((r) => r.to))]);
  /** Universes with fixtures that no route sends. */
  const lost = $derived([...new Set((engine.show?.fixtures ?? []).flatMap((f) => (f.patch ? [f.patch.universe] : [])))]
    .filter((u) => !routes.some((r) => r.universe === u && live(r))).sort((a, b) => a - b));
  const trouble = $derived([
    stats?.interface_error, stats?.artpoll_error && `ArtPoll: ${stats.artpoll_error}`,
    ov?.artnet_dest && `Started with all Art-Net going to ${ov.artnet_dest}`, ov?.interface && `Started to send from ${ov.interface}`, ov?.no_sacn && 'Started without sACN',
    lost.length && `No route for patched universe ${lost.join(", ")}`,
  ].filter(Boolean) as string[]);

  async function change(f: (o: Output) => void) {
    const o = $state.snapshot(out) as Output;
    o.sacn ??= [];
    f(o);
    try { await engine.send({ cmd: 'edit', op: 'set_output', output: o }); error = ''; return true; }
    catch (e) { error = (e as Error).message; return false; }
  }
  const flip = (r: Route) => change((o) => { const x = o[r.kind]![r.i]; if (lit(x)) x.enabled = false; else delete x.enabled; });

  let ifaces = $state<Iface[]>([]);
  $effect(() => { if (engine.connected) engine.send({ cmd: 'list_interfaces' }).then((x) => (ifaces = x)).catch(() => (ifaces = [])); });
  const from = $derived(ifaces.find((f) => f.ip === out.interface));
  const cards = $derived([
    { label: 'Automatic', on: !out.interface, run: () => change((o) => { delete o.interface; }) },
    ...ifaces.map((f) => ({ label: `${f.ip}  ${f.name}`, on: out.interface === f.ip, run: () => change((o) => { o.interface = f.ip; }) })),
  ]);

  // ---- The step for one route
  let draft = $state<Draft | null>(null);
  let was = $state<Route | null>(null);
  function edit(r: Route | null) {
    was = r;
    error = '';
    const a = r?.kind === 'artnet' ? out.artnet[r.i] : null, s = r?.kind === 'sacn' ? out.sacn![r.i] : null;
    const universe = r?.universe ?? lost[0] ?? Math.max(0, ...routes.map((x) => x.universe)) + 1;
    const pa = a?.port_address ?? universe - 1;
    draft = { kind: r?.kind ?? 'artnet', universe, to: a?.destination ?? s?.destination ?? '', net: pa >> 8, sub: (pa >> 4) & 15, uni: pa & 15, sacn: s?.sacn_universe ?? universe, priority: s?.priority ?? 100 };
  }
  /** Host names are fine, but an address of digits must be a whole one. */
  const halfIp = $derived.by(() => {
    const t = draft?.to.trim() ?? '', m = /^(\d+)\.(\d+)\.(\d+)\.(\d+)(:\d+)?$/.exec(t);
    return /^[\d.:]+$/.test(t) && !(m && m.slice(1, 5).every((x) => +x < 256));
  });
  async function save() {
    const d = draft;
    if (!d) return;
    const to = d.to.trim(), off = was && !was.on ? { enabled: false } : {};
    const ok = await change((o) => {
      const r = d.kind === 'artnet'
        ? { universe: d.universe, port_address: (d.net << 8) | (d.sub << 4) | d.uni, destination: to, ...off }
        : { universe: d.universe, sacn_universe: d.sacn, priority: d.priority, ...(to ? { destination: to } : {}), ...off };
      const list = o[d.kind] as unknown[];
      if (was?.kind === d.kind) list[was.i] = r;
      else { if (was) o[was.kind]!.splice(was.i, 1); list.push(r); }
    });
    if (ok) draft = null;
  }
  const remove = async () => { if (was && await change((o) => { o[was!.kind]!.splice(was!.i, 1); })) draft = null; };
</script>

{#snippet row(r: Route, sub: boolean)}
  <div class="rt" class:off={!live(r)}>
    <button type="button" class="on" class:lit={r.on} aria-pressed={r.on} aria-label="Universe {r.universe} to {r.to}" onclick={() => flip(r)}>{r.on ? 'On' : 'Off'}</button>
    <button type="button" class="r" onclick={() => edit(r)}><b>Universe {r.universe}</b><span class="w">{r.what}</span><span class="to">{sub ? '' : r.to}</span><Icon n="right" /></button>
  </div>
{/snippet}
{#snippet num(name: string, k: 'universe' | 'net' | 'sub' | 'uni' | 'sacn' | 'priority', min: number, max: number)}
  <label class="f"><span class="n">{name}</span><input type="number" {min} {max} bind:value={draft![k]} /></label>
{/snippet}

<div class="cp">
  <div class="mid">
    {#if draft}
      <header><button type="button" class="k back" onclick={() => (draft = null)}><Icon n="left" /><span>Back</span></button><h3>{was ? `Universe ${was.universe} to ${was.to}` : 'Add a route'}</h3></header>
      <div class="cells">
        {#each ['artnet', 'sacn'] as const as k (k)}<button type="button" class="k half" class:pick={draft.kind === k} aria-pressed={draft.kind === k} onclick={() => (draft!.kind = k)}><span>{NAME[k]}</span></button>{/each}
        {@render num('Pult universe', 'universe', 1, 9999)}
        {#if draft.kind === 'artnet'}{@render num('Net', 'net', 0, 127)}{@render num('Subnet', 'sub', 0, 15)}{@render num('Universe', 'uni', 0, 15)}
        {:else}{@render num('sACN universe', 'sacn', 1, 63999)}{@render num('Priority', 'priority', 0, 200)}<span class="f"></span>{/if}
        <label class="f full"><span class="n" class:err={halfIp}>{halfIp ? 'Not a whole IP address' : draft.kind === 'artnet' ? 'IP address of the node, or a broadcast address' : 'IP address of the node, empty = multicast'}</span><input bind:value={draft.to} placeholder={draft.kind === 'artnet' ? '192.168.1.50' : 'Multicast'} autocomplete="off" spellcheck="false" /></label>
      </div>
      <div class="keys"><button type="button" class="k yes" disabled={halfIp || (draft.kind === 'artnet' && !draft.to.trim())} onclick={save}><Icon n="save" /><span>Save</span></button><button type="button" class="k" disabled={!was} onclick={remove}><Icon n="trash" /><span>Remove</span></button></div>
      {#if error}<div class="err">{error}</div>{/if}
    {:else}
      <section class="now top">
        <div><div class="nm">{!stats ? 'No engine' : outputSwitch.on ? 'Sending' : 'Output is off'}</div>
          <div class="state">{#if error}<span class="err">{error}</span>{:else if trouble.length}{#each trouble as t (t)}<div class="warn">{t}</div>{/each}{:else}<i class="fine">Every universe has a route</i>{/if}</div></div>
        {#if outputSwitch.on}<button type="button" class="k stop" onclick={() => outputSwitch.turnOff()}><Icon n="power" /><span>Turn off</span></button>
        {:else}<button type="button" class="k go" onclick={() => outputSwitch.ask()}><Icon n="power" /><span>Turn on</span></button>{/if}
        <div class="has">{#each [[stats?.fps.toFixed(1), 'Hz'], [stats?.max_late_ms.toFixed(1), 'ms late'], [stats?.packets_sent, 'packets'], [stats?.send_errors, 'errors']] as [v, n] (n)}<span class:bad={n === 'errors' && !!v}><b>{v ?? '–'}</b> {n}</span>{/each}</div>
      </section>
      <div class="cells">
        <div class="half"><SetCell name="Send from" value={out.interface ? `${out.interface}${from ? '' : ' (not here)'}` : 'Automatic'} opts={cards} /></div>
        {#each ['artnet', 'sacn'] as const as k (k)}<SetCell name={NAME[k]} on={kindOn(k)} toggle={() => change((o) => { if (kindOn(k)) o[`${k}_enabled`] = false; else delete o[`${k}_enabled`]; })} />{/each}
        <div class="half"><SetCell name="Visible to Art-Net tools" on={!!out.artpoll_reply} hint="Answers ArtPoll on UDP 6454. Leave it off when Capture runs on this machine." toggle={() => change((o) => { if (o.artpoll_reply) delete o.artpoll_reply; else o.artpoll_reply = true; })} /></div>
        <label class="f half"><span class="n">Name in sACN tools</span><input value={out.sacn_source_name ?? ''} placeholder="Pult" maxlength="63" autocomplete="off" spellcheck="false" onchange={(e) => { const t = e.currentTarget.value.trim(); change((o) => { if (t) o.sacn_source_name = t; else delete o.sacn_source_name; }); }} /></label>
      </div>
      <div class="list" use:scrollbar>
        {#if by === 'node'}{#each nodes as n (n)}<h4>{n === 'Multicast' ? n : `Node ${n}`}</h4>{#each routes.filter((r) => r.to === n) as r (r.kind + r.i)}{@render row(r, true)}{/each}{/each}
        {:else}{#each routes as r (r.kind + r.i)}{@render row(r, false)}{/each}{/if}
      </div>
      <div class="keys"><button type="button" class="k" onclick={() => edit(null)}><Icon n="plus" /><span>Add a route</span></button></div>
    {/if}
  </div>
</div>

<style>
  .top { display: grid; grid-template-columns: minmax(0, 1fr) 150px; gap: 0 16px; align-items: center; } .has { grid-column: 1 / -1; } .bad, .bad b { color: #f0a49a; }
  .state .fine { margin: 0; } .warn { color: var(--sel); font-weight: 600; line-height: 1.35; }
  .k.stop { color: #f0a49a; background: #2b2b2b; } .k.go { color: #8fd69a; background: #1d3322; } .k.yes:not(:disabled), .k.pick { background: #4a3e14; color: var(--sel); }
  .cells { flex: none; display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); grid-auto-rows: 60px; gap: 8px; margin-bottom: 8px; }
  .half { grid-column: span 2; height: 100%; } .full { grid-column: 1 / -1; }
  /* A field that looks like a SetCell. */
  .f { min-width: 0; display: flex; flex-direction: column; justify-content: center; gap: 5px; padding: 0 14px; background: #232323; font-size: 12.5px; color: #b8b8b8; }
  .f .n { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .f input { width: 100%; height: 21.6px; padding: 0; border: 0; background: none; outline: none; font: inherit; font-size: 18px; line-height: 1.2; font-weight: 700; color: #fff; appearance: textfield; -moz-appearance: textfield; }
  .f input::-webkit-inner-spin-button { appearance: none; } .f input::placeholder { color: #6f6f6f; } .f:focus-within { box-shadow: inset 0 0 0 1px var(--sel); }
  h4 { margin: 0; padding: 14px 16px 8px; font-size: 15px; font-weight: 600; color: #ddd; background: #0d0d0d; } h4:first-child { padding-top: 6px; }
  .rt { display: flex; border-bottom: 1px solid #232323; }
  .on { width: 64px; flex: none; border: 0; border-radius: 0; background: #1e1e1e; color: #8a8a8a; font: inherit; font-size: 14px; font-weight: 700; padding: 0; } .on.lit { background: #1d3322; color: #8fd69a; }
  .r { flex: 1; min-width: 0; height: 52px; display: grid; grid-template-columns: 120px 110px minmax(0, 1fr) auto; align-items: center; gap: 12px; padding: 0 16px; border: 0; border-radius: 0; background: none; text-align: left; font: inherit; font-size: 15px; color: #c4c4c4; font-variant-numeric: tabular-nums; }
  .r b { font-size: 16px; font-weight: 600; color: #eee; white-space: nowrap; } .to { text-align: right; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .off .r, .off .r b { color: #7a7a7a; } .off .lit { background: #1e1e1e; color: #6b8f70; }
</style>
