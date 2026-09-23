<script lang="ts">
  import DOMPurify from "dompurify";
  import { marked } from "marked";
  import { api, LOADER_NAMES, type MrVersion, type Project, type ProjectType, type SearchHit } from "../lib/api";
  import { compact } from "../lib/format";
  import type { Key } from "../lib/i18n";
  import { app, fail, refreshInstances, t, toast } from "../lib/store.svelte";
  import Icon from "../components/Icon.svelte";
  import Monogram from "../components/Monogram.svelte";
  import Segmented from "../components/Segmented.svelte";
  import Select from "../components/Select.svelte";

  let type = $state<ProjectType>("mod");
  let query = $state("");
  let sort = $state("relevance");
  let hits = $state<SearchHit[]>([]);
  let total = $state(0);
  let loading = $state(false);
  let error = $state("");
  let target = $state<string | null>(app.browseTarget ?? app.selected);
  let installed = $state<Set<string>>(new Set());
  let installing = $state<Set<string>>(new Set());
  let open = $state<SearchHit | null>(null);

  // Preset from the palette or an instance's "Add from Modrinth".
  $effect(() => {
    const p = app.browsePreset;
    if (p) {
      query = p.query;
      if (p.type) type = p.type as ProjectType;
      app.browsePreset = null;
    }
  });

  const inst = $derived(app.instances.find((i) => i.id === target) ?? null);
  const usesInstance = $derived(type !== "modpack");

  // What the target instance already has.
  $effect(() => {
    const i = inst;
    installed = new Set();
    if (!i) return;
    const dir = type === "resourcepack" ? "resourcepacks" : type === "shader" ? "shaderpacks" : "mods";
    api.mods(i.id, dir)
      .then((list) => (installed = new Set(list.map((m) => m.projectId).filter((x): x is string => !!x))))
      .catch(() => {});
  });

  let seq = 0;
  async function search(reset: boolean) {
    const my = ++seq;
    loading = true;
    error = "";
    try {
      const r = await api.search({
        query,
        projectType: type,
        loader: usesInstance && inst && inst.loader !== "vanilla" ? inst.loader : null,
        gameVersion: usesInstance && inst ? inst.mcVersion : null,
        sort,
        offset: reset ? 0 : hits.length,
        limit: 24,
      });
      if (my !== seq) return;
      hits = reset ? r.hits : hits.concat(r.hits);
      total = r.total_hits;
    } catch (e) {
      if (my === seq) error = String((e as { message?: string })?.message ?? e);
    } finally {
      if (my === seq) loading = false;
    }
  }

  let timer: ReturnType<typeof setTimeout>;
  $effect(() => {
    void query;
    void type;
    void sort;
    void target;
    clearTimeout(timer);
    timer = setTimeout(() => search(true), 220);
    return () => clearTimeout(timer);
  });

  function more(e: Event) {
    const el = e.currentTarget as HTMLElement;
    if (!loading && hits.length < total && el.scrollHeight - el.scrollTop - el.clientHeight < 300) search(false);
  }

  async function install(h: { project_id: string; title: string }, versionId: string | null = null) {
    if (type === "modpack") {
      installing = new Set(installing).add(h.project_id);
      try {
        const i = await api.installModpack(h.project_id, versionId);
        await refreshInstances();
        app.selected = i.id;
        toast(t("toast.imported", { name: i.name }));
      } catch (e) {
        fail(e);
      } finally {
        const s = new Set(installing);
        s.delete(h.project_id);
        installing = s;
      }
      return;
    }
    if (!inst) {
      toast(t("browse.pickInstance"), "info");
      return;
    }
    installing = new Set(installing).add(h.project_id);
    try {
      const res = await api.install(inst.id, h.project_id, versionId);
      const s = new Set(installed);
      for (const r of res) s.add(r.projectId);
      installed = s;
      toast(
        res.length > 1
          ? `${t("browse.addedTo", { name: inst.name })} · ${t("browse.withDeps", { n: res.length })}`
          : t("browse.addedTo", { name: inst.name }),
      );
      void refreshInstances();
    } catch (e) {
      fail(e);
    } finally {
      const s = new Set(installing);
      s.delete(h.project_id);
      installing = s;
    }
  }

  // ------------------------------------------------------------ detail panel
  let project = $state<Project | null>(null);
  let pversions = $state<MrVersion[] | null>(null);

  $effect(() => {
    const h = open;
    project = null;
    pversions = null;
    if (!h) return;
    api.project(h.project_id).then((p) => open?.project_id === h.project_id && (project = p)).catch(fail);
    const loader = usesInstance && inst && inst.loader !== "vanilla" && type === "mod" ? inst.loader : null;
    api.projectVersions(h.project_id, loader, usesInstance && inst ? inst.mcVersion : null)
      .then((v) => open?.project_id === h.project_id && (pversions = v.slice(0, 30)))
      .catch(() => (pversions = []));
  });

  const body = $derived(
    project ? DOMPurify.sanitize(marked.parse(project.body, { async: false }) as string) : "",
  );

  function links(e: MouseEvent) {
    const a = (e.target as HTMLElement).closest("a");
    if (a) {
      e.preventDefault();
      const href = a.getAttribute("href") ?? "";
      if (href.startsWith("https://")) void api.openUrl(href);
    }
  }

  const types = $derived([
    { value: "mod" as ProjectType, label: t("browse.mods") },
    { value: "modpack" as ProjectType, label: t("browse.modpacks") },
    { value: "resourcepack" as ProjectType, label: t("browse.resourcepacks") },
    { value: "shader" as ProjectType, label: t("browse.shaders") },
  ]);
  const sorts = $derived(
    ["relevance", "downloads", "follows", "newest", "updated"].map((s) => ({
      value: s,
      label: t(`browse.sort.${s}` as Key),
    })),
  );
  const targets = $derived([
    { value: null as string | null, label: t("browse.anyInstance") },
    ...app.instances.map((i) => ({
      value: i.id as string | null,
      label: i.name,
      hint: `${i.mcVersion} ${i.loader === "vanilla" ? "" : LOADER_NAMES[i.loader]}`,
    })),
  ]);

  function statusOf(id: string) {
    if (installing.has(id)) return "installing";
    if (installed.has(id)) return "installed";
    return "idle";
  }
</script>

<div class="wrap">
  <section class="main">
    <div class="top">
      <div class="search">
        <Icon name="search" size={15} />
        <input placeholder={t("browse.search")} bind:value={query} spellcheck="false" />
        {#if loading}<span class="spin"></span>{/if}
      </div>
      <div class="filters">
        <Segmented size="sm" bind:value={type} options={types} />
        <div class="grow"></div>
        {#if usesInstance}
          <span class="faint small">{t("browse.for")}</span>
          <Select bind:value={target} options={targets} width="200px" />
        {/if}
        <Select bind:value={sort} options={sorts} width="140px" />
      </div>
    </div>

    <div class="results scroll" onscroll={more}>
      {#if error}
        <div class="msg">
          <Icon name="warn" size={14} /> {error}
          <button class="btn sm" onclick={() => search(true)}>{t("common.retry")}</button>
        </div>
      {:else if !hits.length && !loading}
        <div class="msg">{t("browse.nothing")}</div>
      {/if}
      {#if total > 0}<div class="count mono">{t("browse.results", { n: total.toLocaleString() })}</div>{/if}
      {#each hits as h (h.project_id)}
        {@const st = statusOf(h.project_id)}
        <div class="hit" class:open={open?.project_id === h.project_id} role="button" tabindex="0"
          onclick={() => (open = h)} onkeydown={(e) => e.key === "Enter" && (open = h)}>
          <Monogram name={h.title} icon={h.icon_url} size={48} />
          <div class="txt">
            <div class="l1">
              <span class="title">{h.title}</span>
              <span class="by">{t("browse.by", { author: h.author })}</span>
            </div>
            <div class="desc">{h.description}</div>
            <div class="l3">
              <span class="mono"><Icon name="download" size={11} />{compact(h.downloads)}</span>
              <span class="mono"><Icon name="heart" size={11} />{compact(h.follows)}</span>
              {#each (h.display_categories.length ? h.display_categories : h.categories).slice(0, 3) as c}
                <span class="cat">{c}</span>
              {/each}
            </div>
          </div>
          <button
            class="btn sm inst"
            disabled={st !== "idle" || (usesInstance && !inst)}
            onclick={(e) => {
              e.stopPropagation();
              install(h);
            }}
          >
            {#if st === "installed"}<Icon name="check" size={13} />{t("browse.installed")}
            {:else if st === "installing"}<span class="spin dark"></span>{t("browse.installing")}
            {:else}<Icon name="download" size={13} />{type === "modpack" ? t("browse.installPack") : t("browse.install")}{/if}
          </button>
        </div>
      {/each}
      {#if loading && hits.length}<div class="skeleton sk"></div>{/if}
      {#if loading && !hits.length}
        {#each Array(6) as _}<div class="skeleton sk"></div>{/each}
      {/if}
    </div>
  </section>

  {#if open}
    <aside class="detail">
      <div class="dh">
        <Monogram name={open.title} icon={open.icon_url} size={56} />
        <div class="dt">
          <h2>{open.title}</h2>
          <span class="faint">{t("browse.by", { author: open.author })}</span>
        </div>
        <button class="btn ghost icon" aria-label={t("common.close")} onclick={() => (open = null)}>
          <Icon name="close" size={15} />
        </button>
      </div>
      <p class="lead">{open.description}</p>
      <div class="links">
        <button class="btn sm" onclick={() => open && api.openUrl(`https://modrinth.com/${open.project_type}/${open.slug}`)}>
          <Icon name="external" size={13} />modrinth.com
        </button>
        {#if project?.source_url}
          <button class="btn sm ghost" onclick={() => project?.source_url && api.openUrl(project.source_url)}>
            <Icon name="link" size={13} />Source
          </button>
        {/if}
        {#if project?.issues_url}
          <button class="btn sm ghost" onclick={() => project?.issues_url && api.openUrl(project.issues_url)}>
            <Icon name="link" size={13} />Issues
          </button>
        {/if}
      </div>

      <div class="scroll dscroll">
        {#if project?.gallery.length}
          <div class="gallery">
            {#each project.gallery.slice(0, 6) as g}
              <img src={g.url} alt={g.title ?? ""} loading="lazy" />
            {/each}
          </div>
        {/if}

        <div class="label sec">{t("browse.versions")}</div>
        {#if pversions === null}
          <div class="skeleton" style="height:120px"></div>
        {:else}
          <div class="vers">
            {#each pversions as v (v.id)}
              <div class="vr">
                <div class="vt">
                  <span class="mono vn">{v.version_number}</span>
                  <span class="faint mono vm">{v.game_versions.slice(-2).join(", ")} · {v.loaders.join(", ")}</span>
                </div>
                <span class="tag" class:accent={v.version_type === "release"}>{v.version_type}</span>
                <button class="btn sm icon" disabled={statusOf(open.project_id) === "installing" || (usesInstance && !inst)}
                  onclick={() => open && install(open, v.id)} title={t("browse.install")}>
                  <Icon name="download" size={13} />
                </button>
              </div>
            {:else}
              <div class="faint">{t("browse.nothing")}</div>
            {/each}
          </div>
        {/if}

        {#if body}
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
          <article class="md" onclick={links}>{@html body}</article>
        {/if}
      </div>
    </aside>
  {/if}
</div>

<style>
  .wrap {
    display: flex;
    height: 100%;
    min-height: 0;
  }
  .main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .top {
    padding: 20px 24px 12px;
    display: grid;
    gap: 12px;
    border-bottom: 1px solid var(--line);
  }
  .search {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 40px;
    padding: 0 14px;
    border-radius: var(--r-lg);
    border: 1px solid var(--line-2);
    background: var(--s1);
    color: var(--text-3);
  }
  .search:focus-within {
    border-color: var(--text-3);
  }
  .search input {
    flex: 1;
    border: 0;
    outline: none;
    background: transparent;
    font-size: 14px;
    user-select: text;
  }
  .filters {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .grow {
    flex: 1;
  }
  .small {
    font-size: 12px;
  }
  .results {
    flex: 1;
    padding: 8px 16px 24px;
  }
  .count {
    padding: 6px 8px 8px;
    font-size: 11px;
    color: var(--text-3);
  }
  .msg {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 24px 8px;
    color: var(--text-2);
  }
  .sk {
    height: 72px;
    margin: 4px 0;
  }
  .hit {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 12px;
    border-radius: var(--r-lg);
    cursor: pointer;
    transition: background var(--t) var(--ease);
  }
  .hit:hover {
    background: var(--s1);
  }
  .hit.open {
    background: var(--s2);
  }
  .txt {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 3px;
  }
  .l1 {
    display: flex;
    align-items: baseline;
    gap: 8px;
    min-width: 0;
  }
  .title {
    font-weight: 600;
    font-size: 14px;
    letter-spacing: -0.01em;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .by {
    font-size: 12px;
    color: var(--text-3);
    white-space: nowrap;
  }
  .desc {
    color: var(--text-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .l3 {
    display: flex;
    align-items: center;
    gap: 12px;
    font-size: 11px;
    color: var(--text-3);
    margin-top: 2px;
  }
  .l3 .mono {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .cat {
    text-transform: lowercase;
  }
  .inst {
    min-width: 104px;
  }
  .spin {
    width: 12px;
    height: 12px;
    border-radius: 50%;
    border: 1.5px solid var(--line-2);
    border-top-color: var(--text);
    animation: spin 0.7s linear infinite;
  }
  .spin.dark {
    border-top-color: var(--text-2);
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .detail {
    width: 420px;
    flex: none;
    display: flex;
    flex-direction: column;
    border-left: 1px solid var(--line);
    background: var(--s1);
    animation: rise 160ms var(--ease);
    min-height: 0;
  }
  .dh {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 20px 20px 0;
  }
  .dt {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 2px;
  }
  h2 {
    margin: 0;
    font-size: 18px;
    font-weight: 600;
    letter-spacing: -0.02em;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .lead {
    margin: 14px 20px 0;
    color: var(--text-2);
  }
  .links {
    display: flex;
    gap: 6px;
    padding: 14px 20px;
    border-bottom: 1px solid var(--line);
  }
  .dscroll {
    flex: 1;
    padding: 16px 20px 24px;
  }
  .gallery {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
    margin-bottom: 18px;
  }
  .gallery img {
    width: 100%;
    aspect-ratio: 16 / 9;
    object-fit: cover;
    border-radius: var(--r);
    border: 1px solid var(--line);
    background: var(--s2);
  }
  .sec {
    margin-bottom: 8px;
  }
  .vers {
    display: grid;
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    overflow: hidden;
    margin-bottom: 20px;
  }
  .vr {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    border-bottom: 1px solid var(--line);
  }
  .vr:last-child {
    border-bottom: 0;
  }
  .vt {
    flex: 1;
    min-width: 0;
    display: grid;
  }
  .vn {
    font-size: 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .vm {
    font-size: 10.5px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .md {
    color: var(--text-2);
    font-size: 13px;
    line-height: 1.6;
    user-select: text;
    overflow-wrap: anywhere;
  }
  .md :global(h1),
  .md :global(h2),
  .md :global(h3) {
    color: var(--text);
    font-size: 14px;
    font-weight: 600;
    margin: 18px 0 6px;
  }
  .md :global(img) {
    max-width: 100%;
    height: auto;
    border-radius: var(--r);
  }
  .md :global(a) {
    color: var(--accent);
    text-decoration: none;
  }
  .md :global(code) {
    font-family: var(--mono);
    font-size: 12px;
    background: var(--s2);
    padding: 1px 4px;
    border-radius: 3px;
  }
  .md :global(pre) {
    overflow: auto;
    background: var(--bg);
    padding: 10px;
    border-radius: var(--r);
  }
  .md :global(hr) {
    border: 0;
    border-top: 1px solid var(--line);
  }
</style>
