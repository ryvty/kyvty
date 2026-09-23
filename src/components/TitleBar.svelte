<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { app, activeAccount, t } from "../lib/store.svelte";
  import { bytes } from "../lib/format";
  import type { Key } from "../lib/i18n";
  import Glyph from "./Glyph.svelte";
  import Head from "./Head.svelte";
  import Icon from "./Icon.svelte";

  const win = (() => {
    try {
      return getCurrentWindow();
    } catch {
      return null;
    }
  })();

  const entry = $derived(Object.entries(app.progress)[0] ?? null);
  const p = $derived(entry?.[1] ?? null);
  const fraction = $derived.by(() => {
    if (!p) return 0;
    if (p.totalBytes > 0) return Math.min(1, p.doneBytes / p.totalBytes);
    if (p.totalFiles > 0) return Math.min(1, p.doneFiles / p.totalFiles);
    return 0;
  });
  const who = $derived.by(() => {
    if (!entry) return "";
    const id = entry[0];
    return app.instances.find((i) => i.id === id)?.name ?? "";
  });

  // Download speed, smoothed.
  let speed = $state(0);
  let last = { bytes: 0, time: 0, key: "" };
  $effect(() => {
    if (!p) {
      speed = 0;
      last = { bytes: 0, time: 0, key: "" };
      return;
    }
    const key = `${p.instanceId}:${p.stage}`;
    const now = performance.now();
    if (last.key === key && now > last.time) {
      const inst = ((p.doneBytes - last.bytes) / (now - last.time)) * 1000;
      if (inst >= 0) speed = speed * 0.7 + inst * 0.3;
    } else {
      speed = 0;
    }
    last = { bytes: p.doneBytes, time: now, key };
  });

  const account = $derived(activeAccount());
  const skin = $derived(account ? app.skins[account.name.toLowerCase()]?.skin : null);
</script>

<header class="bar" data-tauri-drag-region>
  <div class="brand" data-tauri-drag-region>
    <Glyph size={15} />
    <span data-tauri-drag-region>doza</span>
  </div>

  <div class="center" data-tauri-drag-region>
    {#if p}
      <div class="status" data-tauri-drag-region>
        <span class="dot"></span>
        <span class="who">{who}</span>
        <span class="faint">·</span>
        <span>{t(`stage.${p.stage}` as Key)}</span>
        {#if p.totalFiles > 0}
          <span class="mono faint">{p.doneFiles.toLocaleString()}/{p.totalFiles.toLocaleString()}</span>
        {/if}
        {#if speed > 1024}
          <span class="mono faint">{bytes(speed)}/s</span>
        {/if}
      </div>
    {/if}
  </div>

  <button class="cmdk" onclick={() => (app.palette = true)} title={t("key.palette")}>
    <Icon name="search" size={13} />
    <span>{t("common.search")}</span>
    <kbd>Ctrl K</kbd>
  </button>

  <button class="acct" onclick={() => (account ? (app.screen = "settings") : (app.login = true))}>
    {#if account}
      <Head {skin} size={18} />
      <span>{account.name}</span>
    {:else}
      <Icon name="user" size={14} />
      <span>{t("account.signIn")}</span>
    {/if}
  </button>

  <div class="win">
    <button aria-label="Minimize" onclick={() => win?.minimize()}><Icon name="min" size={14} /></button>
    <button aria-label="Maximize" onclick={() => win?.toggleMaximize()}><Icon name="max" size={12} /></button>
    <button aria-label="Close" class="x" onclick={() => win?.close()}><Icon name="close" size={14} /></button>
  </div>

  {#if p}
    <div class="line" class:indet={fraction === 0} style:width="{fraction === 0 ? 30 : fraction * 100}%"></div>
  {/if}
</header>

<style>
  .bar {
    position: relative;
    height: 40px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding-left: 14px;
    border-bottom: 1px solid var(--line);
    background: var(--bg);
    flex: none;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 180px;
    font-family: var(--mono);
    font-weight: 600;
    font-size: 13px;
    letter-spacing: -0.02em;
  }
  .center {
    flex: 1;
    min-width: 0;
    display: flex;
    justify-content: center;
  }
  .status {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 12px;
    color: var(--text-2);
    white-space: nowrap;
    overflow: hidden;
  }
  .who {
    color: var(--text);
    max-width: 180px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent);
    animation: pulse 1.2s ease-in-out infinite;
  }
  .cmdk {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 26px;
    padding: 0 6px 0 9px;
    width: 190px;
    border-radius: var(--r);
    border: 1px solid var(--line);
    background: var(--s1);
    color: var(--text-3);
    font-size: 12px;
    transition: border-color var(--t) var(--ease), color var(--t) var(--ease);
  }
  .cmdk span {
    flex: 1;
    text-align: left;
  }
  .cmdk:hover {
    border-color: var(--line-2);
    color: var(--text-2);
  }
  .acct {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 26px;
    padding: 0 10px 0 5px;
    border: 1px solid transparent;
    border-radius: var(--r);
    background: transparent;
    color: var(--text);
    font-weight: 500;
    max-width: 180px;
  }
  .acct span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .acct:hover {
    background: var(--s2);
  }
  .win {
    display: flex;
    height: 100%;
    margin-left: 4px;
  }
  .win button {
    width: 44px;
    height: 100%;
    border: 0;
    background: transparent;
    color: var(--text-2);
    display: grid;
    place-items: center;
    transition: background var(--t), color var(--t);
  }
  .win button:hover {
    background: var(--s2);
    color: var(--text);
  }
  .win .x:hover {
    background: #e5484d;
    color: #fff;
  }
  .line {
    position: absolute;
    left: 0;
    bottom: -1px;
    height: 2px;
    background: var(--accent);
    transition: width 200ms linear;
  }
  .line.indet {
    animation: slide 1.1s var(--ease) infinite;
  }
  @keyframes slide {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(340%);
    }
  }
</style>
