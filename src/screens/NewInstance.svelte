<script lang="ts">
  import { api, LOADER_NAMES, LOADERS, type Loader, type LoaderVersion, type VersionRow } from "../lib/api";
  import { app, fail, launch, refreshInstances, t, toast } from "../lib/store.svelte";
  import Icon from "../components/Icon.svelte";
  import Segmented from "../components/Segmented.svelte";
  import Select from "../components/Select.svelte";

  type Kind = "release" | "snapshot" | "old";
  let kind = $state<Kind>("release");
  let versions = $state<VersionRow[] | null>(null);
  let failed = $state(false);
  let q = $state("");
  let mc = $state<string | null>(null);
  let loader = $state<Loader>("vanilla");
  let loaderVersions = $state<LoaderVersion[] | null>(null);
  let loaderVersion = $state<string | null>(null);
  let name = $state("");
  let busy = $state(false);

  async function load() {
    failed = false;
    try {
      versions = await api.versions();
      mc ??= versions.find((v) => v.kind === "release")?.id ?? null;
    } catch {
      failed = true;
      versions = [];
    }
  }
  load();

  const shown = $derived(
    (versions ?? []).filter((v) => {
      const k = v.kind === "release" ? "release" : v.kind === "snapshot" ? "snapshot" : "old";
      return k === kind && (!q.trim() || v.id.includes(q.trim()));
    }),
  );

  $effect(() => {
    const m = mc;
    const l = loader;
    loaderVersions = null;
    loaderVersion = null;
    if (!m || l === "vanilla") return;
    api.loaderVersions(l, m)
      .then((list) => {
        if (mc !== m || loader !== l) return;
        loaderVersions = list;
        loaderVersion = list.find((x) => x.stable)?.version ?? list[0]?.version ?? null;
      })
      .catch(() => {
        if (mc === m && loader === l) loaderVersions = [];
      });
  });

  const canCreate = $derived(!!mc && !busy && (loader === "vanilla" || !!loaderVersion));
  const autoName = $derived(mc ? (loader === "vanilla" ? mc : `${mc} ${LOADER_NAMES[loader]}`) : "");

  async function create(play: boolean) {
    if (!mc || !canCreate) return;
    busy = true;
    try {
      const inst = await api.createInstance({ name: name.trim(), mcVersion: mc, loader, loaderVersion });
      await refreshInstances();
      app.selected = inst.id;
      app.instanceTab = "overview";
      app.screen = "play";
      toast(t("toast.created", { name: inst.name }));
      name = "";
      if (play) await launch(inst.id);
    } catch (e) {
      fail(e);
    } finally {
      busy = false;
    }
  }

  function date(s: string) {
    return s ? s.slice(0, 10) : "";
  }
</script>

<div class="wrap">
  <section class="versions">
    <div class="head">
      <h1>{t("new.title")}</h1>
      <div class="tools">
        <Segmented
          size="sm"
          bind:value={kind}
          options={[
            { value: "release", label: t("new.release") },
            { value: "snapshot", label: t("new.snapshot") },
            { value: "old", label: t("new.old") },
          ]}
        />
        <div class="search">
          <Icon name="search" size={13} />
          <input placeholder={t("new.search")} bind:value={q} spellcheck="false" />
        </div>
      </div>
    </div>
    {#if failed}
      <div class="offline">
        <Icon name="warn" size={14} />{t("new.offline")}
        <button class="btn sm" onclick={load}>{t("common.retry")}</button>
      </div>
    {/if}
    <div class="list scroll">
      {#if versions === null}
        {#each Array(12) as _}<div class="skeleton sk"></div>{/each}
      {:else}
        {#each shown as v (v.id)}
          <button class="ver" class:sel={mc === v.id} onclick={() => (mc = v.id)}>
            <span class="id mono">{v.id}</span>
            {#if v.installed}<span class="tag">{t("new.installed")}</span>{/if}
            <span class="grow"></span>
            <span class="date mono">{date(v.releaseTime)}</span>
          </button>
        {/each}
      {/if}
    </div>
  </section>

  <aside class="form">
    <div class="picked">
      <span class="label">{t("inst.version")}</span>
      <span class="big mono">{mc ?? "—"}</span>
    </div>

    <div class="field">
      <span>{t("new.loader")}</span>
      <div class="loaders">
        {#each LOADERS as l}
          <button class:active={loader === l} onclick={() => (loader = l)}>{LOADER_NAMES[l]}</button>
        {/each}
      </div>
    </div>

    {#if loader !== "vanilla"}
      <div class="field">
        <span>{t("new.loaderVersion")}</span>
        {#if loaderVersions === null}
          <div class="skeleton" style="height:32px"></div>
        {:else if !loaderVersions.length}
          <div class="none">{t("new.noLoader", { loader: LOADER_NAMES[loader], mc: mc ?? "" })}</div>
        {:else}
          <Select
            bind:value={loaderVersion}
            searchable={loaderVersions.length > 12}
            options={loaderVersions.map((v) => ({
              value: v.version as string | null,
              label: v.version,
              hint: v.stable ? t("common.stable") : "",
            }))}
          />
        {/if}
      </div>
    {/if}

    <label class="field">
      <span>{t("new.name")}</span>
      <input class="input" placeholder={autoName || t("new.namePlaceholder")} bind:value={name}
        onkeydown={(e) => e.key === "Enter" && create(false)} />
    </label>

    <div class="grow"></div>
    <div class="actions">
      <button class="btn" disabled={!canCreate} onclick={() => create(false)}>{t("new.create")}</button>
      <button class="btn primary" disabled={!canCreate} onclick={() => create(true)}>
        <Icon name="play" size={13} />{t("new.createPlay")}
      </button>
    </div>
  </aside>
</div>

<style>
  .wrap {
    display: flex;
    height: 100%;
    min-height: 0;
  }
  .versions {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    border-right: 1px solid var(--line);
  }
  .head {
    padding: 24px 28px 14px;
    display: grid;
    gap: 14px;
  }
  h1 {
    margin: 0;
    font-size: 20px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  .tools {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .search {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 28px;
    padding: 0 10px;
    border-radius: var(--r);
    border: 1px solid var(--line);
    background: var(--s1);
    color: var(--text-3);
  }
  .search input {
    flex: 1;
    border: 0;
    outline: none;
    background: transparent;
    user-select: text;
  }
  .offline {
    margin: 0 28px 10px;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    color: var(--warn);
  }
  .list {
    flex: 1;
    padding: 0 20px 20px;
  }
  .sk {
    height: 34px;
    margin: 0 8px 4px;
  }
  .ver {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 34px;
    padding: 0 10px;
    border: 0;
    border-radius: var(--r);
    background: transparent;
    text-align: left;
    color: var(--text);
    transition: background var(--t) var(--ease);
  }
  .ver:hover {
    background: var(--s1);
  }
  .ver.sel {
    background: var(--s2);
    box-shadow: inset 2px 0 0 var(--accent);
  }
  .id {
    font-size: 13px;
    font-weight: 500;
  }
  .grow {
    flex: 1;
  }
  .date {
    font-size: 11px;
    color: var(--text-3);
  }
  .form {
    width: 340px;
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 18px;
    padding: 24px;
    background: var(--s1);
  }
  .picked {
    display: grid;
    gap: 6px;
    padding-bottom: 18px;
    border-bottom: 1px solid var(--line);
  }
  .big {
    font-size: 30px;
    font-weight: 500;
    letter-spacing: -0.04em;
    line-height: 1.1;
  }
  .loaders {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 6px;
  }
  .loaders button {
    height: 32px;
    border-radius: var(--r);
    border: 1px solid var(--line-2);
    background: var(--bg);
    color: var(--text-2);
    font-weight: 500;
    transition: all var(--t) var(--ease);
  }
  .loaders button:hover {
    color: var(--text);
    border-color: var(--s4);
  }
  .loaders button.active {
    color: var(--accent-ink);
    background: var(--accent);
    border-color: var(--accent);
  }
  .none {
    font-size: 12px;
    color: var(--warn);
  }
  .actions {
    display: grid;
    grid-template-columns: 1fr 1.4fr;
    gap: 8px;
  }
  .actions .btn {
    height: 36px;
  }
</style>
