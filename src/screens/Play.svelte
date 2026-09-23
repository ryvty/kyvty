<script lang="ts">
  import { api, type Loader, type VersionRow } from "../lib/api";
  import { app, fail, go, importPack, refreshInstances, selectedInstance, t, toast } from "../lib/store.svelte";
  import Glyph from "../components/Glyph.svelte";
  import Icon from "../components/Icon.svelte";
  import InstanceList from "../components/InstanceList.svelte";
  import InstancePane from "../components/InstancePane.svelte";

  const inst = $derived(selectedInstance());
  let latest = $state<VersionRow | null>(null);

  $effect(() => {
    if (!app.instances.length && !latest) {
      api.versions()
        .then((v) => (latest = v.find((x) => x.kind === "release") ?? null))
        .catch(() => {});
    }
  });

  async function quick(loader: Loader) {
    if (!latest) return;
    try {
      const i = await api.createInstance({ name: "", mcVersion: latest.id, loader, loaderVersion: null });
      await refreshInstances();
      app.selected = i.id;
      toast(t("toast.created", { name: i.name }));
    } catch (e) {
      fail(e);
    }
  }

  async function pick() {
    const p = await api.pickMrpack();
    if (p) await importPack(p);
  }
</script>

{#if app.instances.length}
  <div class="play">
    <InstanceList />
    {#if inst}
      {#key inst.id}
        <InstancePane {inst} />
      {/key}
    {/if}
  </div>
{:else}
  <div class="empty">
    <Glyph size={40} />
    <h1>{t("play.empty")}</h1>
    <p>{t("play.emptyHint")}</p>
    <div class="quick">
      <button class="card" disabled={!latest} onclick={() => quick("vanilla")}>
        <span class="label">{t("play.quickVanilla")}</span>
        <span class="v mono">{latest?.id ?? "…"}</span>
        <span class="faint">Vanilla</span>
      </button>
      <button class="card" disabled={!latest} onclick={() => quick("fabric")}>
        <span class="label">{t("play.quickFabric")}</span>
        <span class="v mono">{latest?.id ?? "…"}</span>
        <span class="faint">Fabric</span>
      </button>
      <button class="card" onclick={pick}>
        <span class="label">Modrinth</span>
        <span class="v"><Icon name="import" size={20} /></span>
        <span class="faint">{t("play.import")}</span>
      </button>
    </div>
    <button class="btn ghost" onclick={() => go("new")}>{t("nav.new")} <Icon name="chevron" size={13} /></button>
  </div>
{/if}

<style>
  .play {
    display: flex;
    height: 100%;
    min-height: 0;
  }
  .empty {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    padding: 40px;
    text-align: center;
  }
  h1 {
    margin: 10px 0 0;
    font-size: 22px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  p {
    margin: 0 0 18px;
    max-width: 380px;
    color: var(--text-2);
  }
  .quick {
    display: grid;
    grid-template-columns: repeat(3, 180px);
    gap: 10px;
    margin-bottom: 10px;
  }
  .card {
    display: grid;
    gap: 8px;
    justify-items: start;
    padding: 14px;
    border-radius: var(--r-lg);
    border: 1px solid var(--line-2);
    background: var(--s1);
    text-align: left;
    transition: border-color var(--t) var(--ease), background var(--t) var(--ease);
  }
  .card:hover {
    border-color: var(--accent);
    background: var(--s2);
  }
  .card:disabled {
    opacity: 0.5;
  }
  .v {
    font-size: 20px;
    font-weight: 500;
    letter-spacing: -0.03em;
    height: 26px;
    display: flex;
    align-items: center;
  }
</style>
