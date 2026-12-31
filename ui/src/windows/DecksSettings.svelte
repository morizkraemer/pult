<script lang="ts">
  // DJ decks window settings: where linkscope is. One address for every DJ decks window.
  import type { WindowSpec } from '../lib/layout';
  import { decks } from '../lib/decks.svelte';

  let _: { win: WindowSpec } = $props();
  $effect(() => decks.use());
  const st = $derived(decks.status);
  const now = $derived(st.state === 'connected' ? `Connected to ${st.host ?? st.address}` : st.state === 'searching' ? 'Looking for it on the network' : st.state === 'connecting' ? `Connecting to ${st.host ?? st.address}` : `${st.address}: ${st.error}`);
</script>

<label>
  <span>linkscope address<small class:ok={st.state === 'connected'} class:bad={st.state === 'error'}>{now}</small></span>
  <input value={decks.address} placeholder="Automatic" title="Empty: Pult finds it itself. Or type host:port, e.g. 192.168.1.20:8080" autocomplete="off" spellcheck="false" data-calc="off" onchange={(e) => decks.setAddress(e.currentTarget.value)} />
</label>

<style>
  label { display: flex; align-items: center; gap: 12px; min-height: 60px; padding: 6px 12px; color: #d0d0d0; }
  span { flex: 1; min-width: 0; } small { display: block; margin-top: 3px; font-size: 11.5px; color: var(--dim); } .ok { color: #8fd69a; } .bad { color: #f0a49a; }
  input { width: 50%; height: 44px; padding: 0 12px; border: 0; border-radius: 2px; background: #262626; color: #fff; font: inherit; font-size: 15px; font-weight: 600; outline: none; } input:focus { box-shadow: inset 0 0 0 1px var(--sel); }
</style>
