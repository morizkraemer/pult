<script lang="ts">
  // The DJ decks window's code (waveform drawing, decks feed) loads only when
  // a DJ decks window is first shown, so screens without one never pay for it.
  let props: { mode?: 'all' | 'single'; wave?: 'both' | 'overview' } = $props();
  const load = import('./Decks.svelte');
</script>

{#await load then m}
  <m.default {...props} />
{/await}
