<script lang="ts">
  import { drawHead } from "../lib/skin";

  let { skin, size = 20 }: { skin: string | null | undefined; size?: number } = $props();
  let canvas: HTMLCanvasElement;

  $effect(() => {
    if (canvas) drawHead(canvas, skin ?? null);
  });
</script>

<canvas bind:this={canvas} width="16" height="16" style:width="{size}px" style:height="{size}px"></canvas>

<style>
  canvas {
    image-rendering: pixelated;
    border-radius: 3px;
    flex: none;
    display: block;
    background: var(--s3);
  }
</style>
