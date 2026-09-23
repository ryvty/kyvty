<script lang="ts">
  import { api, type SkinInfo } from "../lib/api";
  import { activeAccount, app, loadSkin, t } from "../lib/store.svelte";
  import Head from "../components/Head.svelte";
  import Icon from "../components/Icon.svelte";
  import Segmented from "../components/Segmented.svelte";
  import SkinViewer from "../components/SkinViewer.svelte";
  import Toggle from "../components/Toggle.svelte";

  let q = $state("");
  let current = $state<SkinInfo | null>(null);
  let loading = $state(false);
  let missing = $state(false);
  let animation = $state<"idle" | "walk" | "run" | "fly">("walk");
  let back = $state<"cape" | "elytra">("cape");
  let rotate = $state(true);
  let recent = $state<string[]>(readRecent());

  function readRecent(): string[] {
    try {
      return JSON.parse(localStorage.getItem("doza.recentSkins") ?? "[]");
    } catch {
      return [];
    }
  }

  function remember(name: string) {
    recent = [name, ...recent.filter((r) => r.toLowerCase() !== name.toLowerCase())].slice(0, 8);
    try {
      localStorage.setItem("doza.recentSkins", JSON.stringify(recent));
    } catch {
      /* private mode */
    }
  }

  async function show(name: string) {
    name = name.trim();
    if (!name) return;
    q = name;
    loading = true;
    const s = await loadSkin(name, true);
    loading = false;
    current = s ?? { name, skin: null, cape: null, slim: false, skinUrl: null };
    missing = !s?.skin;
    remember(name);
  }

  $effect(() => {
    const preset = app.skinQuery;
    if (preset) {
      app.skinQuery = null;
      void show(preset);
    } else if (!current) {
      const acc = activeAccount();
      if (acc) void show(acc.name);
    }
  });

  function httpsUrl(u: string) {
    return u.replace(/^http:\/\//, "https://");
  }
</script>

<div class="wrap">
  <section class="stage">
    <SkinViewer
      skin={current?.skin ?? null}
      cape={current?.cape ?? null}
      slim={current?.slim ?? false}
      {animation}
      {back}
      {rotate}
    />
    <div class="anim">
      <Segmented
        size="sm"
        bind:value={animation}
        options={[
          { value: "idle", label: t("skins.idle") },
          { value: "walk", label: t("skins.walk") },
          { value: "run", label: t("skins.run") },
          { value: "fly", label: t("skins.fly") },
        ]}
      />
    </div>
    {#if missing && current}
      <div class="note">{t("skins.noSkin", { name: current.name })}</div>
    {/if}
  </section>

  <aside class="side">
    <h1>{t("skins.title")}</h1>
    <form class="look" onsubmit={(e) => (e.preventDefault(), show(q))}>
      <input class="input" placeholder={t("skins.lookup")} bind:value={q} spellcheck="false" maxlength="32" />
      <button class="btn" disabled={loading || !q.trim()}>{loading ? "…" : t("skins.show")}</button>
    </form>

    {#if current}
      <div class="who">
        <Head skin={current.skin} size={40} />
        <div>
          <div class="name">{current.name}</div>
          <div class="faint mono small">
            {current.slim ? t("skins.slim") : t("skins.classic")}{current.cape ? ` · ${t("skins.cape").toLowerCase()}` : ""}
          </div>
        </div>
      </div>
    {/if}

    <div class="opts">
      {#if current?.cape}
        <div class="opt">
          <span>{t("skins.elytra")}</span>
          <Toggle checked={back === "elytra"} onchange={(v) => (back = v ? "elytra" : "cape")} />
        </div>
      {/if}
      <div class="opt">
        <span>Auto-rotate</span>
        <Toggle bind:checked={rotate} />
      </div>
    </div>

    <div class="acts">
      {#if current?.skinUrl}
        <button class="btn" onclick={() => current?.skinUrl && api.openUrl(httpsUrl(current.skinUrl))}>
          <Icon name="download" size={14} />{t("skins.download")}
        </button>
      {/if}
      <button class="btn ghost" onclick={() => api.openUrl("https://ely.by/skins")}>
        <Icon name="external" size={14} />{t("skins.change")}
      </button>
    </div>

    {#if recent.length}
      <div class="label">{t("skins.recent")}</div>
      <div class="recent">
        {#each recent as r (r)}
          <button class="rc" class:sel={current?.name.toLowerCase() === r.toLowerCase()} onclick={() => show(r)}>
            <Head skin={app.skins[r.toLowerCase()]?.skin} size={18} />
            <span>{r}</span>
          </button>
        {/each}
      </div>
    {/if}
  </aside>
</div>

<style>
  .wrap {
    display: flex;
    height: 100%;
    min-height: 0;
  }
  .stage {
    position: relative;
    flex: 1;
    min-width: 0;
    background-color: var(--bg);
    background-image: radial-gradient(var(--s3) 1px, transparent 1px);
    background-size: 22px 22px;
    background-position: center;
  }
  .anim {
    position: absolute;
    left: 50%;
    bottom: 22px;
    transform: translateX(-50%);
  }
  .note {
    position: absolute;
    top: 18px;
    left: 50%;
    transform: translateX(-50%);
    padding: 7px 12px;
    border-radius: var(--r);
    background: var(--s2);
    border: 1px solid var(--line-2);
    color: var(--text-2);
    font-size: 12px;
    white-space: nowrap;
  }
  .side {
    width: 320px;
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 24px;
    border-left: 1px solid var(--line);
    background: var(--s1);
    overflow: auto;
  }
  h1 {
    margin: 0;
    font-size: 20px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  .look {
    display: flex;
    gap: 8px;
  }
  .who {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px;
    border-radius: var(--r-lg);
    border: 1px solid var(--line);
    background: var(--bg);
  }
  .name {
    font-weight: 600;
    font-size: 15px;
    letter-spacing: -0.01em;
  }
  .small {
    font-size: 11px;
  }
  .opts {
    display: grid;
    gap: 10px;
  }
  .opt {
    display: flex;
    align-items: center;
    justify-content: space-between;
    color: var(--text-2);
  }
  .acts {
    display: grid;
    gap: 6px;
  }
  .acts .btn {
    justify-content: flex-start;
  }
  .recent {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: -8px;
  }
  .rc {
    display: flex;
    align-items: center;
    gap: 7px;
    height: 28px;
    padding: 0 10px 0 5px;
    border-radius: var(--r);
    border: 1px solid var(--line);
    background: var(--bg);
    color: var(--text-2);
    font-size: 12px;
  }
  .rc:hover,
  .rc.sel {
    color: var(--text);
    border-color: var(--line-2);
  }
</style>
