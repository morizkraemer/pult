<script lang="ts">
  // MA3 Menu > DMX Protocols: what Pult sends, from which network card, and to which
  // nodes. A switch acts at once; a node opens its own step, which says what universe goes
  // where in it and is sent with Save. The show stores one route per universe and node
  // address; here the routes to one address with one protocol are a node.
  // Every change is one set_output edit, so Oops undoes it. The big switch belongs to this
  // pultd, not to the show.
  import '../center.css';
  import Icon from '../components/Icon.svelte';
  import SetCell from '../components/SetCell.svelte';
  import { engine } from '../lib/engine.svelte';
  import { outputSwitch } from '../lib/outputSwitch.svelte';
  import { scrollbar } from '../lib/scrollbar';
  import type { InputConfig, Show } from '../lib/types';

  type Output = Show['output'];
  type Kind = 'artnet' | 'sacn';
  /** The routes `at` (places in the show's list) that go to one address, all on or all off. */
  type Node = { kind: Kind; to: string; on: boolean; at: number[]; universes: number[]; /** Each universe and where it goes in the node. */ ways: [number, string][] };
  /** One universe of a node while it is edited: both protocols' fields, so switching keeps what was typed. */
  type Line = { universe: number; net: number; sub: number; uni: number; sacn: number; priority: number };
  type Draft = { kind: Kind; to: string; label: string; lines: Line[] };
  type Iface = { name: string; ip: string; loopback: boolean };

  const out = $derived(engine.show?.output ?? { artnet: [], sacn: [] });
  const stats = $derived(engine.connected ? engine.snap?.output : undefined);
  const ov = $derived(stats?.overrides);
  let error = $state('');

  // `enabled` is left out of the show when true.
  const lit = (x: { enabled?: boolean }) => x.enabled !== false;
  const kindOn = (k: Kind) => out[`${k}_enabled`] !== false;
  const NAME: Record<Kind, string> = { artnet: 'Art-Net', sacn: 'sACN' };
  const nodes = $derived.by(() => {
    const all = new Map<string, Node>();
    for (const kind of ['artnet', 'sacn'] as const) (out[kind] ?? []).forEach((r, i) => {
      const to = r.destination ?? 'Multicast', on = lit(r), key = `${kind} ${on} ${to}`;
      const n = all.get(key) ?? { kind, to, on, at: [], universes: [], ways: [] };
      n.at.push(i);
      n.universes.push(r.universe);
      n.ways.push([r.universe, 'sacn_universe' in r ? `${r.sacn_universe}` : `${r.port_address >> 8}.${(r.port_address >> 4) & 15}.${r.port_address & 15}`]);
      all.set(key, n);
    });
    return [...all.values()].sort((a, b) => Math.min(...a.universes) - Math.min(...b.universes));
  });
  const live = (n: Node) => n.on && kindOn(n.kind);
  /** Universes with fixtures that go to no node. */
  const lost = $derived([...new Set((engine.show?.fixtures ?? []).flatMap((f) => (f.patch ? [f.patch.universe] : [])))]
    .filter((u) => !nodes.some((n) => n.universes.includes(u) && live(n))).sort((a, b) => a - b));
  const trouble = $derived([
    stats?.interface_error, stats?.artpoll_error && `ArtPoll: ${stats.artpoll_error}`,
    ov?.artnet_dest && `Started with all Art-Net going to ${ov.artnet_dest}`, ov?.interface && `Started to send from ${ov.interface}`, ov?.no_sacn && 'Started without sACN',
    lost.length && `Patched, but goes to no node: universe ${lost.join(', ')}`,
  ].filter(Boolean) as string[]);

  async function change(f: (o: Output) => void) {
    const o = $state.snapshot(out) as Output;
    o.sacn ??= [];
    f(o);
    try { await engine.send({ cmd: 'edit', op: 'set_output', output: o }); error = ''; return true; }
    catch (e) { error = (e as Error).message; return false; }
  }
  const flip = (n: Node) => change((o) => n.at.forEach((i) => { const x = o[n.kind]![i]; if (n.on) x.enabled = false; else delete x.enabled; }));

  // ---- In: another desk plays Pult's controls (drawn in Menu > Surfaces)
  const input = $derived<InputConfig>(engine.show?.input ?? { bindings: [] });
  async function setIn(p: Partial<InputConfig>) {
    try { await engine.send({ cmd: 'set_input', input: { ...input, bindings: input.bindings ?? [], ...p } }); error = ''; }
    catch (e) { error = (e as Error).message; }
  }
  /** Typing universes turns sACN in on, clearing them turns it off. */
  function universesIn(text: string) {
    const u = text.split(/[\s,]+/).map(Number).filter((n) => Number.isInteger(n) && n >= 1 && n <= 63999);
    setIn({ sacn_in_universes: u, sacn_in: u.length > 0 });
  }
  const noneIn = $derived(!!input.sacn_in && !input.sacn_in_universes?.length);

  let ifaces = $state<Iface[]>([]);
  $effect(() => { if (engine.connected) engine.send({ cmd: 'list_interfaces' }).then((x) => (ifaces = x)).catch(() => (ifaces = [])); });
  const from = $derived(ifaces.find((f) => f.ip === out.interface));
  const cards = $derived([
    { label: 'Automatic', on: !out.interface, run: () => change((o) => { delete o.interface; }) },
    ...ifaces.map((f) => ({ label: `${f.ip}  ${f.name}`, on: out.interface === f.ip, run: () => change((o) => { o.interface = f.ip; }) })),
  ]);

  // ---- The step for one node
  let draft = $state<Draft | null>(null);
  let was = $state<Node | null>(null);
  const line = (universe: number, pa: number, sacn: number, priority = 100): Line => ({ universe, net: pa >> 8, sub: (pa >> 4) & 15, uni: pa & 15, sacn, priority });
  function edit(n: Node | null) {
    was = n;
    error = '';
    draft = { kind: n?.kind ?? 'artnet', to: n && n.to !== 'Multicast' ? n.to : '', label: n ? out.node_labels?.[n.to] ?? '' : '', lines: !n ? [line(lost[0] ?? 1, 0, lost[0] ?? 1)]
      : n.kind === 'artnet' ? n.at.map((i) => line(out.artnet[i].universe, out.artnet[i].port_address, out.artnet[i].universe))
      : n.at.map((i) => { const r = out.sacn![i]; return line(r.universe, (r.sacn_universe - 1) & 0x7fff, r.sacn_universe, r.priority); }) };
  }
  /** The next universe goes to the node's next one. */
  function add() {
    const l = draft!.lines.at(-1);
    draft!.lines.push(l ? line(l.universe + 1, (((l.net << 8) | (l.sub << 4) | l.uni) + 1) & 0x7fff, l.sacn + 1, l.priority) : line(lost[0] ?? 1, 0, lost[0] ?? 1));
  }
  /** Host names are fine, but an address of digits must be a whole one. */
  const halfIp = $derived.by(() => {
    const t = draft?.to.trim() ?? '', m = /^(\d+)\.(\d+)\.(\d+)\.(\d+)(:\d+)?$/.exec(t);
    return /^[\d.:]+$/.test(t) && !(m && m.slice(1, 5).every((x) => +x < 256));
  });
  /** Takes the node's routes out and puts `routes` in the place of the first. */
  function put(o: Output, kind: Kind, routes: unknown[], label: Record<string, string> = {}) {
    const at = was?.kind === kind ? was.at[0] : o[kind]!.length;
    if (was) (o[was.kind] as unknown[]) = (o[was.kind] as unknown[]).filter((_, i) => !was!.at.includes(i));
    (o[kind] as unknown[]).splice(at, 0, ...routes);
    // A label belongs to the address and goes with its last route.
    const used = new Set([...o.artnet.map((r) => r.destination), ...o.sacn!.map((r) => r.destination ?? 'Multicast')]);
    o.node_labels = Object.fromEntries(Object.entries({ ...o.node_labels, ...label }).filter(([a, l]) => l && used.has(a)));
  }
  async function save() {
    const d = draft;
    if (!d) return;
    const to = d.to.trim(), off = was && !was.on ? { enabled: false } : {};
    if (await change((o) => put(o, d.kind, d.lines.map((l) => d.kind === 'artnet'
      ? { universe: l.universe, port_address: (l.net << 8) | (l.sub << 4) | l.uni, destination: to, ...off }
      : { universe: l.universe, sacn_universe: l.sacn, priority: l.priority, ...(to ? { destination: to } : {}), ...off }), { [to || 'Multicast']: d.label.trim() }))) draft = null;
  }
  const remove = async () => { if (was && await change((o) => put(o, was!.kind, []))) draft = null; };
</script>

{#snippet num(l: Line, k: keyof Line, name: string, min: number, max: number)}
  <input type="number" {min} {max} bind:value={l[k]} aria-label={name} />
{/snippet}

<div class="midpage">
  <div class="mid">
    {#if draft}
      <header><button type="button" class="k back" onclick={() => (draft = null)}><Icon n="left" /><span>Back</span></button><h3>{was ? `Node ${was.to}` : 'Add a node'}</h3></header>
      <div class="cells">
        {#each ['artnet', 'sacn'] as const as k (k)}<button type="button" class="k half" class:pick={draft.kind === k} aria-pressed={draft.kind === k} onclick={() => (draft!.kind = k)}><span>{NAME[k]}</span></button>{/each}
        <label class="f half"><span class="n" class:err={halfIp}>{halfIp ? 'Not a whole IP address' : draft.kind === 'artnet' ? 'IP address, or a broadcast address' : 'IP address, empty = multicast'}</span><input bind:value={draft.to} placeholder={draft.kind === 'artnet' ? '192.168.1.50' : 'Multicast'} autocomplete="off" spellcheck="false" /></label>
        <label class="f half"><span class="n">Label</span><input bind:value={draft.label} placeholder="None" maxlength="60" autocomplete="off" spellcheck="false" /></label>
      </div>
      <div class="list uni" class:sacn={draft.kind === 'sacn'} use:scrollbar>
        <div class="l hd"><span>Pult universe</span><span></span>{#if draft.kind === 'artnet'}<span>Net</span><span>Subnet</span><span>Universe</span>{:else}<span>sACN universe</span><span>Priority</span>{/if}<span></span></div>
        {#each draft.lines as l, i (l)}
          <div class="l">
            {@render num(l, 'universe', 'Pult universe', 1, 9999)}<span class="to"><Icon n="right" /></span>
            {#if draft.kind === 'artnet'}{@render num(l, 'net', 'Net', 0, 127)}{@render num(l, 'sub', 'Subnet', 0, 15)}{@render num(l, 'uni', 'Universe', 0, 15)}
            {:else}{@render num(l, 'sacn', 'sACN universe', 1, 63999)}{@render num(l, 'priority', 'Priority', 0, 200)}{/if}
            <button type="button" aria-label="Take universe {l.universe} out" onclick={() => draft!.lines.splice(i, 1)}><Icon n="close" /></button>
          </div>
        {/each}
      </div>
      <div class="keys"><button type="button" class="k" onclick={add}><Icon n="plus" /><span>Add a universe</span></button></div>
      <div class="keys end"><button type="button" class="k yes" disabled={halfIp || !draft.lines.length || (draft.kind === 'artnet' && !draft.to.trim())} onclick={save}><Icon n="save" /><span>Save</span></button><button type="button" class="k" disabled={!was} onclick={remove}><Icon n="trash" /><span>Remove node</span></button></div>
      {#if error}<div class="err">{error}</div>{/if}
    {:else}
      <section class="now top">
        <div><div class="nm">{!stats ? 'No engine' : outputSwitch.on ? 'Sending' : 'Output is off'}</div>
          <div class="state">{#if error}<span class="err">{error}</span>{:else if trouble.length}{#each trouble as t (t)}<div class="warn">{t}</div>{/each}{:else}<i class="fine">Every universe goes to a node</i>{/if}</div></div>
        {#if outputSwitch.on}<button type="button" class="k stop" onclick={() => outputSwitch.turnOff()}><Icon n="power" /><span>Turn off</span></button>
        {:else}<button type="button" class="k go" onclick={() => outputSwitch.ask()}><Icon n="power" /><span>Turn on</span></button>{/if}
        <div class="has">{#each [[stats?.fps.toFixed(1), 'Hz'], [stats?.max_late_ms.toFixed(1), 'ms late'], [stats?.packets_sent, 'packets'], [stats?.send_errors, 'errors']] as [v, n] (n)}<span class:bad={n === 'errors' && !!v}><b>{v ?? '–'}</b> {n}</span>{/each}</div>
      </section>
      <div class="cells">
        <div class="half"><SetCell objects name="Send from" value={out.interface ? `${out.interface}${from ? '' : ' (not here)'}` : 'Automatic'} opts={cards} /></div>
        {#each ['artnet', 'sacn'] as const as k (k)}<SetCell name={NAME[k]} on={kindOn(k)} toggle={() => change((o) => { if (kindOn(k)) o[`${k}_enabled`] = false; else delete o[`${k}_enabled`]; })} />{/each}
        <div class="half"><SetCell name="Visible to Art-Net tools" on={!!out.artpoll_reply} hint="Answers ArtPoll on UDP 6454. Leave it off when Capture runs on this machine." toggle={() => change((o) => { if (o.artpoll_reply) delete o.artpoll_reply; else o.artpoll_reply = true; })} /></div>
        <label class="f half"><span class="n">Name in sACN tools</span><input value={out.sacn_source_name ?? ''} placeholder="Pult" maxlength="63" autocomplete="off" spellcheck="false" onchange={(e) => { const t = e.currentTarget.value.trim(); change((o) => { if (t) o.sacn_source_name = t; else delete o.sacn_source_name; }); }} /></label>
      </div>
      <div class="list" use:scrollbar>
        {#each nodes as n (`${n.kind} ${n.at[0]}`)}
          <div class="rt" class:off={!live(n)}>
            <button type="button" class="on" class:lit={n.on} aria-pressed={n.on} aria-label="{NAME[n.kind]} to {n.to}" onclick={() => flip(n)}>{n.on ? 'On' : 'Off'}</button>
            <button type="button" class="r" onclick={() => edit(n)}><span class="who"><b>{n.to}</b>{#if out.node_labels?.[n.to]}<small>{out.node_labels[n.to]}</small>{/if}</span><span>{NAME[n.kind]}</span><span class="us">{#each n.ways as [u, way], i (i)}<span>Universe {u}</span><Icon n="right" size={9} /><span class="way">{way}</span>{/each}</span><Icon n="right" /></button>
          </div>
        {/each}
      </div>
      <div class="keys"><button type="button" class="k" onclick={() => edit(null)}><Icon n="plus" /><span>Add a node</span></button></div>
      <h4>In, from another desk</h4>
      <div class="cells">
        <SetCell name="Art-Net in" on={!!input.artnet_in} hint="UDP 6454. What its channels do is set in Surfaces" toggle={() => setIn({ artnet_in: !input.artnet_in })} />
        <SetCell name="sACN in" on={!!input.sacn_in} hint="What its channels do is set in Surfaces" toggle={() => setIn({ sacn_in: !input.sacn_in })} />
        <label class="f half"><span class="n" class:need={noneIn}>{noneIn ? 'sACN in needs a universe' : 'sACN universes in'}</span><input value={(input.sacn_in_universes ?? []).join(' ')} placeholder="None" inputmode="numeric" autocomplete="off" data-calc="off" onchange={(e) => universesIn(e.currentTarget.value)} /></label>
      </div>
    {/if}
  </div>
</div>

<style>
  .top { display: grid; grid-template-columns: minmax(0, 1fr) 150px; gap: 0 16px; align-items: center; } .has { grid-column: 1 / -1; } .bad, .bad b { color: #f0a49a; }
  .state .fine { margin: 0; } .warn { color: var(--sel); font-weight: 600; line-height: 1.35; }
  .k.stop { color: #f0a49a; background: #2b2b2b; } .k.go { color: #8fd69a; background: #1d3322; } .k.yes:not(:disabled), .k.pick { background: #4a3e14; color: var(--sel); }
  .need { color: var(--sel); }
  .rt { display: flex; border-bottom: 1px solid #232323; }
  .on { width: 64px; flex: none; border: 0; border-radius: 0; background: #1e1e1e; color: #8a8a8a; font: inherit; font-size: 14px; font-weight: 700; padding: 0; } .on.lit { background: #1d3322; color: #8fd69a; }
  .r { flex: 1; min-width: 0; min-height: 52px; display: grid; grid-template-columns: 160px 70px minmax(0, 1fr) auto; align-items: center; gap: 12px; padding: 0 16px; border: 0; border-radius: 0; background: none; text-align: left; font: inherit; font-size: 15px; color: #c4c4c4; font-variant-numeric: tabular-nums; }
  .r b { font-size: 16px; font-weight: 600; color: #eee; white-space: nowrap; } .who { min-width: 0; display: flex; flex-direction: column; gap: 2px; } .who > * { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; } .who small { font-size: 13px; color: #8a8a8a; } .us { padding: 14px 0; display: grid; grid-template-columns: auto auto minmax(52px, auto); justify-content: end; align-items: center; gap: 6px 10px; line-height: 24px; white-space: nowrap; } .way { font-weight: 600; color: #eee; } .off .way { color: #7a7a7a; }
  .off .r, .off .r b { color: #7a7a7a; } .off .lit { background: #1e1e1e; color: #6b8f70; }
  .uni { flex-shrink: 1; } .l { display: grid; grid-template-columns: 1.2fr 24px 1fr 1fr 1fr 52px; align-items: center; gap: 8px; height: 52px; padding-left: 16px; border-bottom: 1px solid #232323; color: #a8a8a8; }
  .sacn .l { grid-template-columns: 1.2fr 24px 1.54fr 1.54fr 52px; } .hd { height: 34px; font-size: 12.5px; background: #1b1b1b; }
  .l input { min-width: 0; height: 40px; padding: 0 10px; margin-left: -10px; border: 0; border-radius: 2px; background: none; outline: none; font: inherit; font-size: 18px; font-weight: 700; color: #fff; appearance: textfield; -moz-appearance: textfield; } .l input:hover, .l input:focus { background: #262626; }
  .l input::-webkit-inner-spin-button { appearance: none; } .l button { height: 100%; border: 0; background: none; color: #a8a8a8; font-size: 15px; } .end { margin-top: 16px; }
</style>
