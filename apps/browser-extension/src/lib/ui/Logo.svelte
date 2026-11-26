<script lang="ts">
  let { size = 20 }: { size?: number } = $props();
</script>

<!-- Lyrust mark: three lyric lines, the current one in rust orange. -->
<svg width={size} height={size} viewBox="0 0 24 24" aria-hidden="true" focusable="false">
  <rect x="1" y="1" width="22" height="22" rx="6" fill="var(--color-graphite-900)" stroke="var(--color-graphite-700)" />
  <rect x="6" y="6.5" width="9" height="2" rx="1" fill="var(--color-graphite-500)" />
  <rect x="5" y="11" width="14" height="2.5" rx="1.25" fill="var(--color-rust-500)" />
  <rect x="7" y="16" width="10" height="2" rx="1" fill="var(--color-graphite-500)" />
</svg>
