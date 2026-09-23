<script lang="ts">
  import { onMount } from "svelte";
  import type { SkinViewer as Viewer } from "skinview3d";
  import { fallbackSkin } from "../lib/skin";

  let {
    skin,
    cape = null,
    slim = false,
    animation = "idle",
    back = "cape",
    rotate = true,
  }: {
    skin: string | null;
    cape?: string | null;
    slim?: boolean;
    animation?: "idle" | "walk" | "run" | "fly";
    back?: "cape" | "elytra";
    rotate?: boolean;
  } = $props();

  let host: HTMLDivElement;
  let canvas: HTMLCanvasElement;
  let viewer = $state<Viewer | null>(null);
  let sv: typeof import("skinview3d") | null = null;

  onMount(() => {
    let disposed = false;
    let ro: ResizeObserver | undefined;
    import("skinview3d").then((mod) => {
      if (disposed) return;
      sv = mod;
      const v = new mod.SkinViewer({
        canvas,
        width: host.clientWidth,
        height: host.clientHeight,
        zoom: 0.68,
        fov: 38,
      });
      v.background = null;
      v.globalLight.intensity = 2.4;
      v.cameraLight.intensity = 0.9;
      v.controls.enablePan = false;
      v.autoRotateSpeed = 0.6;
      viewer = v;
      ro = new ResizeObserver(() => v.setSize(host.clientWidth, host.clientHeight));
      ro.observe(host);
    });
    return () => {
      disposed = true;
      ro?.disconnect();
      viewer?.dispose();
    };
  });

  $effect(() => {
    viewer?.loadSkin(skin ?? fallbackSkin(), { model: slim ? "slim" : "default" });
  });
  $effect(() => {
    if (!viewer) return;
    if (cape) viewer.loadCape(cape, { backEquipment: back });
    else viewer.resetCape();
  });
  $effect(() => {
    if (!viewer || !sv) return;
    const a =
      animation === "walk"
        ? new sv.WalkingAnimation()
        : animation === "run"
          ? new sv.RunningAnimation()
          : animation === "fly"
            ? new sv.FlyingAnimation()
            : new sv.IdleAnimation();
    viewer.animation = a;
  });
  $effect(() => {
    if (viewer) viewer.autoRotate = rotate;
  });
</script>

<div class="host" bind:this={host}>
  <canvas bind:this={canvas}></canvas>
</div>

<style>
  .host {
    position: absolute;
    inset: 0;
  }
  canvas {
    display: block;
    cursor: grab;
  }
  canvas:active {
    cursor: grabbing;
  }
</style>
