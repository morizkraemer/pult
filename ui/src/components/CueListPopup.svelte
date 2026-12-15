<script lang="ts">
  // The cue list an executor's Load or Goto key opens (MA3): Pult's Dropdown
  // with the sequence's cues; the loaded (Load) or current (Goto) cue is marked.
  import PickDropdown, { type PickSpec } from './PickDropdown.svelte';
  import { cueList, pickCue, seqOfExec } from '../lib/cueList.svelte';
  import { engine } from '../lib/engine.svelte';
  import { cueNum } from '../lib/execDisplay';

  const o = $derived(cueList.open);
  function spec(): PickSpec {
    const e = engine.show?.executors.find((x) => x.id === o?.executor);
    const seq = seqOfExec(e);
    const s = engine.show?.sequences.find((q) => q.id === seq);
    if (!o || seq == null || !s) return { title: 'No sequence on this executor', choices: [], onpick: () => {} };
    const snap = engine.snap;
    const mark = o.goto ? snap?.playbacks.find((p) => p.sequence === seq && !p.releasing)?.cue_number : snap?.state.loaded?.[String(seq)];
    return { title: `${o.goto ? 'Goto' : 'Load'} · ${s.name || `Sequence ${seq}`}`,
      choices: s.cues.map((c) => ({ words: String(c.number), no: cueNum(c.number), name: c.name || '', on: mark === c.number })),
      onpick: (w) => { if (w != null) pickCue(seq, Number(w), o.goto); } };
  }
</script>

{#if o}{#key o}<PickDropdown at={o.at} spec={spec} onclose={() => (cueList.open = null)} />{/key}{/if}
