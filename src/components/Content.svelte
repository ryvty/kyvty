<script lang="ts">
  import { api, type Instance, type ModInfo, type Update } from "../lib/api";
  import { bytes } from "../lib/format";
  import { app, fail, go, refreshInstances, t, toast } from "../lib/store.svelte";
  import Icon from "./Icon.svelte";
  import Monogram from "./Monogram.svelte";
  import Segmented from "./Segmented.svelte";
  import Toggle from "./Toggle.svelte";

  let { inst }: { inst: Instance } = $props();

  type Kind = "mods" | "resourcepacks" | "shaderpacks";
  let kind = $state<Kind>("mods");
  let items = $state<ModInfo[] | null>(null);
  let filter = $state("");
  let updates = $state<Update[] | null>(null);
  let checking = $state(false);
  let updating = $state(false);

  async function load() {
    try {
      items = await api.mods(inst.id, kind);
    } catch (e) {
      items = [];
      fail(e);
    }
  }

  $effect(() => {
    void inst.id;
    void kind;
    items = null;
    updates = null;
    void load();
  });

  const shown = $derived(
    (items ?? []).filter((m) =>
      filter.trim()
        ? `${m.name} ${m.id ?? ""} ${m.file}`.toLowerCase().includes(filter.trim().toLowerCase())
        : true,
    ),
  );
  const updateFor = $derived(new Map((updates ?? []).map((u) => [u.file, u])));

  async function toggle(m: ModInfo, on: boolean) {
    try {
      const file = await api.modToggle(inst.id, kind, m.file, on);
      m.file = file;
      m.enabled = on;
    } catch (e) {
      fail(e);
      await load();
    }
  }

  // Two-step delete: first click arms, second click (within 3s) deletes.
  let armed = $state<string | null>(null);
  let armTimer: ReturnType<typeof setTimeout> | undefined;

  async function remove(m: ModInfo) {
    if (armed !== m.file) {
      armed = m.file;
      clearTimeout(armTimer);
      armTimer = setTimeout(() => (armed = null), 3000);
      return;
    }
    armed = null;
    try {
      await api.modRemove(inst.id, kind, m.file);
      items = (items ?? []).filter((x) => x.file !== m.file);
      void refreshInstances();
    } catch (e) {
      fail(e);
    }
  }

  async function check() {
    checking = true;
    try {
      updates = await api.checkUpdates(inst.id);
      if (!updates.length) toast(t("content.upToDate"), "info");
    } catch (e) {
      fail(e);
    } finally {
      checking = false;
    }
  }

  async function applyAll(list: Update[]) {
    updating = true;
    let n = 0;
    for (const u of list) {
      try {
        await api.applyUpdate(inst.id, u.file, u.latest);
        n++;
      } catch (e) {
        fail(e);
      }
    }
    updating = false;
    updates = (updates ?? []).filter((u) => !list.includes(u));
    toast(t("toast.updated", { n }));
    await load();
  }

  function browse() {
    app.browseTarget = inst.id;
    app.browsePreset = { query: "", type: kind === "mods" ? "mod" : kind === "resourcepacks" ? "resourcepack" : "shader" };
    go("browse");
  }
</script>

<div class="bar">
  <Segmented
    size="sm"
    bind:value={kind}
    options={[
      { value: "mods", label: t("content.mods") },
      { value: "resourcepacks", label: t("content.resourcepacks") },
      { value: "shaderpacks", label: t("content.shaderpacks") },
    ]}
  />
  <input class="input filter" placeholder={t("content.filter")} bind:value={filter} spellcheck="false" />
  <div class="grow"></div>
  {#if kind === "mods" && inst.loader !== "vanilla"}
    {#if updates?.length}
      <button class="btn sm primary" disabled={updating} onclick={() => applyAll(updates ?? [])}>
        <Icon name="download" size={13} />{t("content.updateAll")} · {updates.length}
      </button>
    {:else}
      <button class="btn sm" disabled={checking} onclick={check}>
        <Icon name="refresh" size={13} />{checking ? t("content.updating") : t("content.checkUpdates")}
      </button>
    {/if}
  {/if}
  <button class="btn sm" onclick={browse}><Icon name="plus" size={13} />{t("content.add")}</button>
  <button class="btn sm ghost icon" title={t("common.open")} onclick={() => api.openFolder(inst.id, kind)}>
    <Icon name="folder" size={14} />
  </button>
</div>

{#if items === null}
  <div class="rows">
    {#each Array(5) as _}<div class="skeleton sk"></div>{/each}
  </div>
{:else if !shown.length}
  <div class="empty">
    <p>{t("content.empty")}</p>
    <button class="btn" onclick={browse}><Icon name="cube" size={14} />{t("content.add")}</button>
  </div>
{:else}
  <div class="rows">
    {#each shown as m (m.file)}
      {@const up = updateFor.get(m.file)}
      <div class="row" class:off={!m.enabled}>
        <Monogram name={m.name} icon={m.icon} size={32} />
        <div class="txt">
          <div class="l1">
            <span class="name">{m.name}</span>
            {#if m.version}<span class="ver mono">{m.version}</span>{/if}
            {#if up}<span class="tag accent mono">→ {up.latest.version_number}</span>{/if}
          </div>
          <div class="l2">
            {#if m.authors.length}<span>{m.authors.slice(0, 3).join(", ")}</span><span class="dot">·</span>{/if}
            <span class="mono">{m.file}</span><span class="dot">·</span><span class="mono">{bytes(m.size)}</span>
          </div>
        </div>
        {#if up}
          <button class="btn sm" disabled={updating} onclick={() => applyAll([up])}><Icon name="download" size={13} /></button>
        {/if}
        <Toggle checked={m.enabled} onchange={(v) => toggle(m, v)} />
        <button
          class="btn sm ghost del"
          class:icon={armed !== m.file}
          class:armed={armed === m.file}
          title={t("content.removeConfirm", { name: m.name })}
          onclick={() => remove(m)}
        >
          <Icon name="trash" size={14} />{#if armed === m.file}{t("common.delete")}{/if}
        </button>
      </div>
    {/each}
  </div>
{/if}

<style>
  .bar {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 14px;
  }
  .filter {
    width: 180px;
    height: 28px;
  }
  .grow {
    flex: 1;
  }
  .rows {
    display: grid;
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    overflow: hidden;
  }
  .sk {
    height: 52px;
    border-radius: 0;
    border-bottom: 1px solid var(--line);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 9px 12px;
    border-bottom: 1px solid var(--line);
    transition: background var(--t) var(--ease);
  }
  .row:last-child {
    border-bottom: 0;
  }
  .row:hover {
    background: var(--s1);
  }
  .row.off .txt {
    opacity: 0.45;
  }
  .txt {
    flex: 1;
    min-width: 0;
  }
  .l1 {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .name {
    font-weight: 500;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .ver {
    font-size: 11px;
    color: var(--text-3);
    white-space: nowrap;
  }
  .l2 {
    font-size: 11.5px;
    color: var(--text-3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .l2 .mono {
    font-size: 11px;
  }
  .dot {
    margin: 0 6px;
    opacity: 0.6;
  }
  .del {
    color: var(--text-3);
  }
  .del:hover,
  .del.armed {
    color: var(--danger);
  }
  .del.armed {
    background: var(--danger-dim);
  }
  .empty {
    display: grid;
    justify-items: start;
    gap: 12px;
    padding: 28px 0;
    color: var(--text-2);
  }
  .empty p {
    margin: 0;
  }
</style>
