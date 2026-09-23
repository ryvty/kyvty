<script lang="ts">
  import { api, LOADER_NAMES, type Instance } from "../lib/api";
  import { ago, duration } from "../lib/format";
  import type { Key } from "../lib/i18n";
  import { app, t } from "../lib/store.svelte";
  import Content from "./Content.svelte";
  import Icon from "./Icon.svelte";
  import InstanceSettings from "./InstanceSettings.svelte";
  import LaunchButton from "./LaunchButton.svelte";
  import LogView from "./LogView.svelte";
  import Monogram from "./Monogram.svelte";
  import Segmented from "./Segmented.svelte";

  let { inst }: { inst: Instance } = $props();

  const run = $derived(app.run[inst.id]);
  const last = $derived(run?.last);
  const problem = $derived(last && (last.state === "crashed" || last.state === "error") ? last : null);
  const memory = $derived(inst.memoryMb ?? app.settings?.memoryMb ?? 4096);

  const tabs = $derived([
    { value: "overview" as const, label: t("tab.overview") },
    { value: "content" as const, label: t("tab.content") },
    { value: "logs" as const, label: t("tab.logs") },
    { value: "settings" as const, label: t("tab.settings") },
  ]);

  const folders = ["mods", "resourcepacks", "shaderpacks", "screenshots", "saves"] as const;

  const dir = $derived.by(() => {
    const root = app.info?.dataDir ?? "";
    const sep = root.includes("\\") ? "\\" : "/";
    return [root, "instances", inst.id].join(sep);
  });
  const tail = $derived((app.logs[inst.id] ?? []).slice(-7));
</script>

<section class="pane">
  <div class="hero">
    <Monogram name={inst.name} size={52} live={run?.state === "running"} />
    <div class="title">
      <h1>{inst.name}</h1>
      <div class="meta mono">
        <span>{inst.mcVersion}</span>
        <span class="sep">/</span>
        <span>{LOADER_NAMES[inst.loader]}{inst.loaderVersion ? ` ${inst.loaderVersion}` : ""}</span>
        {#if inst.modCount}
          <span class="sep">/</span>
          <span>{inst.modCount} {t("play.mods").toLowerCase()}</span>
        {/if}
      </div>
    </div>
    <LaunchButton {inst} />
  </div>

  <div class="tabs">
    <Segmented bind:value={app.instanceTab} options={tabs} />
  </div>

  <div class="body scroll">
    {#if app.instanceTab === "overview"}
      {#if problem}
        <div class="problem">
          <div class="ph">
            <Icon name="warn" size={15} />
            <strong>{t(`state.${problem.state}` as Key)}</strong>
            {#if problem.code != null}<span class="mono faint">exit {problem.code}</span>{/if}
            <div class="grow"></div>
            <button class="btn sm" onclick={() => (app.instanceTab = "logs")}>{t("crash.openLogs")}</button>
          </div>
          {#if problem.message}<p class="mono msg">{problem.message}</p>{/if}
          {#each problem.diagnosis as d}
            <p>{t(`crash.${d.kind}` as Key)}</p>
            {#if d.detail}<pre class="mono">{d.detail}</pre>{/if}
          {:else}
            {#if problem.state === "crashed"}<p>{t("crash.unknown")}</p>{/if}
          {/each}
        </div>
      {/if}

      <div class="stats">
        <div>
          <span class="label">{t("play.playtime")}</span>
          <span class="val mono">{inst.playtimeSecs ? duration(inst.playtimeSecs) : "0m"}</span>
        </div>
        <div>
          <span class="label">{t("play.lastPlayed")}</span>
          <span class="val mono">{inst.lastPlayed ? ago(inst.lastPlayed) : t("play.never")}</span>
        </div>
        <div>
          <span class="label">{t("play.mods")}</span>
          <span class="val mono">{inst.modCount}</span>
        </div>
        <div>
          <span class="label">{t("inst.memory")}</span>
          <span class="val mono">{(memory / 1024).toFixed(memory % 1024 ? 1 : 0)} GB</span>
        </div>
      </div>

      <div class="block">
        <span class="label">{t("play.details")}</span>
        <dl class="details">
          <dt>{t("inst.version")}</dt>
          <dd class="mono">{inst.mcVersion}{inst.loader !== "vanilla" ? ` · ${LOADER_NAMES[inst.loader]} ${inst.loaderVersion ?? t("common.latest")}` : ""}</dd>
          <dt>{t("inst.java")}</dt>
          <dd class="mono">{inst.javaPath ?? app.settings?.javaPath ?? t("inst.javaAuto")}</dd>
          <dt>{t("inst.resolution")}</dt>
          <dd class="mono">{inst.width && inst.height ? `${inst.width}×${inst.height}` : t("play.auto")}</dd>
          <dt>{t("play.folder")}</dt>
          <dd class="mono path">
            <button class="plink" onclick={() => api.openFolder(inst.id, "game")}>{dir}</button>
          </dd>
        </dl>
      </div>

      {#if tail.length}
        <div class="block">
          <div class="bh">
            <span class="label">{t("play.console")}</span>
            <button class="btn sm ghost" onclick={() => (app.instanceTab = "logs")}>
              {t("crash.openLogs")}<Icon name="chevron" size={12} />
            </button>
          </div>
          <div class="tail mono">
            {#each tail as l, i (i)}
              <div class="tl {l.level}">{l.message.split("\n")[0]}</div>
            {/each}
          </div>
        </div>
      {/if}

      <div class="block">
        <span class="label">{t("folders.title")}</span>
        <div class="folders">
          <button class="btn" onclick={() => api.openFolder(inst.id, "game")}>
            <Icon name="folder" size={14} />{t("folders.game")}
          </button>
          {#each folders as f}
            <button class="btn ghost mono" onclick={() => api.openFolder(inst.id, f)}>{f}</button>
          {/each}
        </div>
      </div>
    {:else if app.instanceTab === "content"}
      <Content {inst} />
    {:else if app.instanceTab === "logs"}
      <LogView {inst} />
    {:else}
      <InstanceSettings {inst} />
    {/if}
  </div>
</section>

<style>
  .pane {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .hero {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 26px 28px 20px;
  }
  .title {
    flex: 1;
    min-width: 0;
  }
  h1 {
    margin: 0;
    font-size: 24px;
    font-weight: 600;
    letter-spacing: -0.025em;
    line-height: 1.15;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .meta {
    margin-top: 5px;
    font-size: 12px;
    color: var(--text-2);
    display: flex;
    gap: 7px;
    white-space: nowrap;
  }
  .sep {
    color: var(--text-3);
  }
  .tabs {
    padding: 0 28px 14px;
    border-bottom: 1px solid var(--line);
  }
  .body {
    flex: 1;
    padding: 22px 28px 28px;
  }
  .stats {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    overflow: hidden;
  }
  .stats > div {
    display: grid;
    gap: 6px;
    padding: 16px 18px;
    border-right: 1px solid var(--line);
  }
  .stats > div:last-child {
    border-right: 0;
  }
  .val {
    font-size: 20px;
    font-weight: 500;
    letter-spacing: -0.03em;
  }
  .block {
    margin-top: 26px;
    display: grid;
    gap: 10px;
  }
  .details {
    display: grid;
    grid-template-columns: 110px 1fr;
    margin: 0;
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    overflow: hidden;
  }
  .details dt,
  .details dd {
    margin: 0;
    padding: 9px 14px;
    border-bottom: 1px solid var(--line);
    min-width: 0;
  }
  .details dt {
    color: var(--text-3);
    font-size: 12px;
  }
  .details dd {
    font-size: 12px;
    color: var(--text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .details dt:nth-last-of-type(1),
  .details dd:last-of-type {
    border-bottom: 0;
  }
  .plink {
    border: 0;
    padding: 0;
    background: none;
    font: inherit;
    color: var(--text-2);
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .plink:hover {
    color: var(--text);
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  .bh {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin: -4px 0 -2px;
  }
  .tail {
    padding: 10px 14px;
    border-radius: var(--r-lg);
    border: 1px solid var(--line);
    background: #08080a;
    font-size: 11.5px;
    line-height: 1.6;
    color: var(--text-2);
  }
  .tl {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tl.WARN {
    color: var(--warn);
  }
  .tl.ERROR {
    color: var(--danger);
  }
  .folders {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .folders .mono {
    font-size: 12px;
  }
  .problem {
    margin-bottom: 18px;
    padding: 14px 16px;
    border-radius: var(--r-lg);
    border: 1px solid #ff5c5040;
    background: #ff5c500d;
    user-select: text;
    animation: rise 160ms var(--ease);
  }
  .ph {
    display: flex;
    align-items: center;
    gap: 9px;
    color: var(--danger);
  }
  .ph strong {
    font-weight: 600;
  }
  .grow {
    flex: 1;
  }
  .problem p {
    margin: 10px 0 0;
    color: var(--text);
  }
  .problem .msg {
    font-size: 12px;
    color: var(--text-2);
    white-space: pre-wrap;
  }
  pre {
    margin: 8px 0 0;
    padding: 8px 10px;
    border-radius: var(--r);
    background: var(--bg);
    color: var(--text-2);
    font-size: 11.5px;
    white-space: pre-wrap;
  }
</style>
