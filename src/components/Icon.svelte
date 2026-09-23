<script lang="ts">
  import { icons, type IconName } from "../lib/icons";

  let { name, size = 16, stroke = 1.5 }: { name: IconName; size?: number; stroke?: number } = $props();
  const filled = $derived(name === "play" || name === "stop");
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 20 20"
  fill={filled ? "currentColor" : "none"}
  stroke="currentColor"
  stroke-width={filled ? 0 : stroke}
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  <path d={icons[name]} />
</svg>

<style>
  svg {
    flex: none;
    display: block;
  }
</style>
