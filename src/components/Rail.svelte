<script lang="ts">
  import { app, go, t, type Screen } from "../lib/store.svelte";
  import type { IconName } from "../lib/icons";
  import Icon from "./Icon.svelte";

  const items: { id: Screen; icon: IconName; key: "nav.play" | "nav.new" | "nav.browse" | "nav.skins"; n: number }[] = [
    { id: "play", icon: "play", key: "nav.play", n: 1 },
    { id: "new", icon: "plus", key: "nav.new", n: 2 },
    { id: "browse", icon: "cube", key: "nav.browse", n: 3 },
    { id: "skins", icon: "person", key: "nav.skins", n: 4 },
  ];
</script>

<nav class="rail">
  {#each items as it (it.id)}
    <button class:active={app.screen === it.id} onclick={() => go(it.id)} aria-label={t(it.key)}>
      <Icon name={it.icon} size={18} />
      <span class="tip">{t(it.key)} <kbd>Ctrl {it.n}</kbd></span>
    </button>
  {/each}
  <div class="grow"></div>
  <button class:active={app.screen === "settings"} onclick={() => go("settings")} aria-label={t("nav.settings")}>
    <Icon name="gear" size={18} />
    <span class="tip">{t("nav.settings")} <kbd>Ctrl ,</kbd></span>
  </button>
</nav>

<style>
  .rail {
    width: 56px;
    flex: none;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    padding: 10px 0;
    border-right: 1px solid var(--line);
    background: var(--bg);
  }
  .grow {
    flex: 1;
  }
  button {
    position: relative;
    width: 38px;
    height: 38px;
    display: grid;
    place-items: center;
    border: 0;
    border-radius: var(--r);
    background: transparent;
    color: var(--text-3);
    transition: background var(--t) var(--ease), color var(--t) var(--ease);
  }
  button:hover {
    color: var(--text);
    background: var(--s1);
  }
  .active {
    color: var(--text);
    background: var(--s2);
  }
  .active::before {
    content: "";
    position: absolute;
    left: -9px;
    top: 9px;
    bottom: 9px;
    width: 2px;
    border-radius: 2px;
    background: var(--accent);
  }
  .tip {
    position: absolute;
    left: calc(100% + 10px);
    top: 50%;
    transform: translate(-4px, -50%);
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 5px 8px;
    border-radius: var(--r);
    background: var(--s3);
    border: 1px solid var(--line-2);
    color: var(--text);
    font-size: 12px;
    white-space: nowrap;
    opacity: 0;
    pointer-events: none;
    z-index: 60;
    transition: opacity var(--t) var(--ease), transform var(--t) var(--ease);
  }
  button:hover .tip {
    opacity: 1;
    transform: translate(0, -50%);
    transition-delay: 350ms;
  }
</style>
