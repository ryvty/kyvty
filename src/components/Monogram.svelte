<script lang="ts">
  import { monogram } from "../lib/format";

  let { name, size = 32, icon = null, live = false }: { name: string; size?: number; icon?: string | null; live?: boolean } = $props();
  let broken = $state(false);
</script>

<span class="mg" class:live style:width="{size}px" style:height="{size}px" style:font-size="{Math.round(size * 0.34)}px">
  {#if icon && !broken}
    <img src={icon} alt="" loading="lazy" onerror={() => (broken = true)} />
  {:else}
    {monogram(name)}
  {/if}
</span>

<style>
  .mg {
    flex: none;
    display: grid;
    place-items: center;
    border-radius: var(--r);
    background: var(--s2);
    border: 1px solid var(--line-2);
    font-family: var(--mono);
    font-weight: 600;
    letter-spacing: -0.04em;
    color: var(--text-2);
    overflow: hidden;
    transition: border-color var(--t) var(--ease);
  }
  .live {
    border-color: var(--accent);
    color: var(--accent);
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
</style>
