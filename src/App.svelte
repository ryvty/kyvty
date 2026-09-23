<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "./lib/api";
  import { app, go, importPack, init, launch, selectedInstance, t } from "./lib/store.svelte";
  import LoginModal from "./components/LoginModal.svelte";
  import Palette from "./components/Palette.svelte";
  import Rail from "./components/Rail.svelte";
  import TitleBar from "./components/TitleBar.svelte";
  import Toasts from "./components/Toasts.svelte";
  import Browse from "./screens/Browse.svelte";
  import NewInstance from "./screens/NewInstance.svelte";
  import Play from "./screens/Play.svelte";
  import Settings from "./screens/Settings.svelte";
  import Skins from "./screens/Skins.svelte";

  let bootError = $state("");

  onMount(() => {
    let unlisten: (() => void) | undefined;
    (async () => {
      try {
        await init();
      } catch (e) {
        bootError = String((e as { message?: string })?.message ?? e);
      }
      api.windowReady().catch(() => {});
      try {
        const { getCurrentWebview } = await import("@tauri-apps/api/webview");
        unlisten = await getCurrentWebview().onDragDropEvent((e) => {
          const p = e.payload;
          if (p.type === "enter" || p.type === "over") app.dragging = true;
          else if (p.type === "leave") app.dragging = false;
          else if (p.type === "drop") {
            app.dragging = false;
            const pack = p.paths.find((x) => x.toLowerCase().endsWith(".mrpack"));
            if (pack) void importPack(pack);
          }
        });
      } catch {
        /* not in Tauri */
      }
    })();
    return () => unlisten?.();
  });

  function typing(el: EventTarget | null) {
    const n = el as HTMLElement | null;
    return !!n && (n.tagName === "INPUT" || n.tagName === "TEXTAREA" || n.isContentEditable);
  }

  function keys(e: KeyboardEvent) {
    const mod = e.ctrlKey || e.metaKey;
    if (mod && e.key.toLowerCase() === "k") {
      e.preventDefault();
      app.palette = !app.palette;
      return;
    }
    if (mod && ["1", "2", "3", "4"].includes(e.key)) {
      e.preventDefault();
      go((["play", "new", "browse", "skins"] as const)[Number(e.key) - 1]);
      return;
    }
    if (mod && e.key === ",") {
      e.preventDefault();
      go("settings");
      return;
    }
    // Block browser-ish shortcuts that make no sense in an app.
    if ((mod && ["r", "p", "u", "f", "g", "j"].includes(e.key.toLowerCase())) || e.key === "F5") {
      e.preventDefault();
      return;
    }
    if (
      e.key === "Enter" &&
      !mod &&
      app.screen === "play" &&
      !app.palette &&
      !app.login &&
      !typing(e.target) &&
      (e.target as HTMLElement)?.tagName !== "BUTTON"
    ) {
      const inst = selectedInstance();
      const st = inst ? app.run[inst.id]?.state : null;
      if (inst && st !== "running" && st !== "preparing") {
        e.preventDefault();
        void launch(inst.id);
      }
    }
  }

  function menu(e: MouseEvent) {
    if (!typing(e.target) && !window.getSelection()?.toString()) e.preventDefault();
  }
</script>

<svelte:window onkeydown={keys} oncontextmenu={menu} />

<div class="shell">
  <TitleBar />
  <div class="row">
    <Rail />
    <main>
      {#if bootError}
        <div class="boot">{bootError}</div>
      {:else if app.ready}
        {#key app.screen}
          <div class="screen">
            {#if app.screen === "play"}
              <Play />
            {:else if app.screen === "new"}
              <NewInstance />
            {:else if app.screen === "browse"}
              <Browse />
            {:else if app.screen === "skins"}
              <Skins />
            {:else}
              <Settings />
            {/if}
          </div>
        {/key}
      {/if}
    </main>
  </div>
</div>

{#if app.dragging}
  <div class="drop">
    <div>{t("play.dropHint")}</div>
  </div>
{/if}

<LoginModal />
<Palette />
<Toasts />

<style>
  .shell {
    height: 100vh;
    display: flex;
    flex-direction: column;
    border: 1px solid var(--line);
  }
  .row {
    flex: 1;
    display: flex;
    min-height: 0;
  }
  main {
    flex: 1;
    min-width: 0;
    min-height: 0;
    position: relative;
  }
  .screen {
    position: absolute;
    inset: 0;
    animation: fade 140ms var(--ease);
  }
  @keyframes fade {
    from {
      opacity: 0;
    }
  }
  .boot {
    padding: 28px;
    color: var(--danger);
    font-family: var(--mono);
    user-select: text;
  }
  .drop {
    position: fixed;
    inset: 8px;
    z-index: 300;
    display: grid;
    place-items: center;
    border: 1.5px dashed var(--accent);
    border-radius: var(--r-lg);
    background: #0b0b0ccc;
    color: var(--accent);
    font-size: 15px;
    font-weight: 500;
    pointer-events: none;
  }
</style>
