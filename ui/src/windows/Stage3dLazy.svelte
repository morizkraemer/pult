<script lang="ts">
  // The 3D window's code loads only when
  // a 3D window is first shown, so screens without one never pay for it.
  import type { WindowSettings } from '../lib/layout';
  let props: { id: string; settings: WindowSettings } = $props();
  const load = import('./Stage3d.svelte');
</script>

{#await load then m}
  <m.default {...props} />
{/await}
