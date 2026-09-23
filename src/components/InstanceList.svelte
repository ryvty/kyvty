<script lang="ts">
  import { api, LOADER_NAMES } from "../lib/api";
  import { ago } from "../lib/format";
  import { app, go, importPack, t } from "../lib/store.svelte";
  import Icon from "./Icon.svelte";
  import Monogram from "./Monogram.svelte";

  let filter = $state("");
  const shown = $derived(
    filter.trim()
      ? app.instances.filter((i) =>
          `${i.name} ${i.mcVersion} ${i.loader}`.toLowerCase().includes(filter.trim().toLowerCase()),
        )
      : app.instances,
  );

  async function pick() {
    const p = await api.pickMrpack();
    if (p) await importPack(p);
  }

  function key(e: KeyboardEvent) {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    const idx = shown.findIndex((i) => i.id === app.selected);
    const next = shown[Math.max(0, Math.min(shown.length - 1, idx + (e.key === "ArrowDown" ? 1 : -1)))];
    if (next) app.selected = next.id;
    e.preventDefault();
  }
</script>

<aside class="side">
  <div class="head">
    <span class="label">{t("play.instances")}</span>
    <span class="count mono">{app.instances.length}</span>
    <div class="grow"></div>
    <button class="btn ghost sm icon" title={t("play.import")} onclick={pick}><Icon name="import" size={14} /></button>
    <button class="btn ghost sm icon" title={t("play.new")} onclick={() => go("new")}><Icon name="plus" size={14} /></button>
  </div>
  {#if app.instances.length > 6}
    <div class="filter">
      <input class="input" placeholder={t("content.filter")} bind:value={filter} spellcheck="false" />
    </div>
  {/if}
  <div class="list scroll" role="listbox" tabindex="0" onkeydown={key}>
    {#each shown as i (i.id)}
      {@const run = app.run[i.id]}
      {@const live = run?.state === "running" || run?.state === "preparing"}
      <button
        class="row"
        class:sel={i.id === app.selected}
        role="option"
        aria-selected={i.id === app.selected}
        onclick={() => (app.selected = i.id)}
      >
        <Monogram name={i.name} size={34} {live} />
        <span class="txt">
          <span class="name">
            {#if i.pinned}<Icon name="pin" size={11} />{/if}
            {i.name}
          </span>
          <span class="meta mono">
            {i.mcVersion}{#if i.loader !== "vanilla"}<span class="sep">·</span>{LOADER_NAMES[i.loader]}{/if}{#if i.modCount}<span class="sep">·</span>{i.modCount}{/if}
          </span>
        </span>
        <span class="when mono">
          {#if run?.state === "running"}
            <span class="live-dot"></span>
          {:else if run?.state === "preparing"}
            <span class="live-dot slow"></span>
          {:else}
            {ago(i.lastPlayed)}
          {/if}
        </span>
      </button>
    {/each}
  </div>
</aside>

<style>
  .side {
    width: 292px;
    flex: none;
    display: flex;
    flex-direction: column;
    border-right: 1px solid var(--line);
    min-height: 0;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 44px;
    padding: 0 8px 0 16px;
  }
  .count {
    font-size: 11px;
    color: var(--text-3);
  }
  .grow {
    flex: 1;
  }
  .filter {
    padding: 0 10px 8px;
  }
  .filter .input {
    height: 28px;
  }
  .list {
    flex: 1;
    padding: 0 8px 12px;
    outline: none;
  }
  .row {
    position: relative;
    width: 100%;
    display: flex;
    align-items: center;
    gap: 11px;
    padding: 7px 8px;
    border: 0;
    border-radius: var(--r);
    background: transparent;
    text-align: left;
    transition: background var(--t) var(--ease);
  }
  .row:hover {
    background: var(--s1);
  }
  .row.sel {
    background: var(--s2);
  }
  .row.sel::before {
    content: "";
    position: absolute;
    left: -8px;
    top: 12px;
    bottom: 12px;
    width: 2px;
    border-radius: 2px;
    background: var(--accent);
  }
  .txt {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 1px;
  }
  .name {
    display: flex;
    align-items: center;
    gap: 5px;
    font-weight: 500;
    color: var(--text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .name :global(svg) {
    color: var(--text-3);
  }
  .meta {
    font-size: 11px;
    color: var(--text-3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sep {
    margin: 0 5px;
    opacity: 0.6;
  }
  .when {
    font-size: 11px;
    color: var(--text-3);
    flex: none;
  }
  .live-dot {
    display: inline-block;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--accent);
    box-shadow: 0 0 0 3px var(--accent-dim);
  }
  .live-dot.slow {
    animation: pulse 1.2s ease-in-out infinite;
  }
</style>
