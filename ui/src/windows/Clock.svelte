<script lang="ts">
  let now = $state(new Date());
  $effect(() => { const t = setInterval(() => (now = new Date()), 1000); return () => clearInterval(t); });
</script>

<div class="box"><div class="clock m">{now.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' })}</div></div>

<style>
  /* The time scales with the window, never past its edges. */
  .box { height: 100%; container-type: size; }
  .clock { height: 100%; display: flex; align-items: center; justify-content: center; white-space: nowrap; overflow: hidden;
    font-size: clamp(10px, min(11cqw, 55cqh), 96px); color: var(--bright); }
</style>
