<script lang="ts">
  import glyph from "../lib/glyph.svg?raw";

  let { size = 16 }: { size?: number } = $props();
</script>

<span class="glyph" style:width="{size}px" style:height="{size}px" aria-hidden="true">{@html glyph}</span>

<style>
  .glyph {
    display: inline-block;
    flex: none;
    color: var(--text);
  }
  .glyph :global(svg) {
    width: 100%;
    height: 100%;
    display: block;
  }
</style>
