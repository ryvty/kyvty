<script lang="ts">
  import type { Instance } from "../lib/api";
  import { api } from "../lib/api";
  import { clock } from "../lib/format";
  import type { Key } from "../lib/i18n";
  import { activeAccount, app, launch, t } from "../lib/store.svelte";
  import Icon from "./Icon.svelte";

  let { inst }: { inst: Instance } = $props();

  let now = $state(Date.now());
  $effect(() => {
    const id = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(id);
  });

  let server = $state("");
  let joining = $state(false);

  const run = $derived(app.run[inst.id]);
  const p = $derived(app.progress[inst.id]);
  const fraction = $derived.by(() => {
    if (!p) return 0;
    if (p.totalBytes > 0) return p.doneBytes / p.totalBytes;
    if (p.totalFiles > 0) return p.doneFiles / p.totalFiles;
    return 0;
  });
  const phase = $derived(run?.state === "preparing" || run?.state === "running" ? run.state : "idle");
  const account = $derived(activeAccount());
</script>

<div class="wrap">
  {#if joining && phase === "idle"}
    <input
      class="input server mono"
      placeholder={t("play.joinPlaceholder")}
      bind:value={server}
      spellcheck="false"
      onkeydown={(e) => e.key === "Enter" && launch(inst.id, server)}
    />
  {/if}
  {#if phase === "idle"}
    <button
      class="btn ghost icon join"
      class:on={joining}
      title={t("play.join")}
      onclick={() => (joining = !joining)}
    >
      <Icon name="server" size={15} />
    </button>
  {/if}

  {#if phase === "running"}
    <button class="launch stop" onclick={() => api.kill(inst.id)}>
      <Icon name="stop" size={13} />
      <span>{t("play.stop")}</span>
      <span class="mono clock">{clock((now - (run?.startedAt ?? now)) / 1000)}</span>
    </button>
  {:else if phase === "preparing"}
    <div class="launch prep" role="progressbar" aria-valuenow={Math.round(fraction * 100)}>
      <div class="fill" style:width="{fraction * 100}%"></div>
      <span class="stage">{p ? t(`stage.${p.stage}` as Key) : t("play.starting")}</span>
      <span class="mono pct">{p && fraction > 0 ? `${Math.floor(fraction * 100)}%` : ""}</span>
    </div>
  {:else if !account}
    <button class="launch" onclick={() => (app.login = true)}>
      <Icon name="user" size={15} />
      <span>{t("play.signInToPlay")}</span>
    </button>
  {:else}
    <button class="launch" onclick={() => launch(inst.id, joining ? server : undefined)}>
      <Icon name="play" size={15} />
      <span>{t("play.play")}</span>
      <kbd>↵</kbd>
    </button>
  {/if}
</div>

<style>
  .wrap {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .server {
    width: 200px;
    height: 40px;
    animation: rise 120ms var(--ease);
  }
  .join {
    width: 40px;
    height: 40px;
  }
  .join.on {
    color: var(--accent);
    background: var(--s2);
  }
  .launch {
    position: relative;
    overflow: hidden;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 40px;
    min-width: 168px;
    padding: 0 16px 0 18px;
    border-radius: var(--r);
    border: 1px solid var(--accent);
    background: var(--accent);
    color: var(--accent-ink);
    font-size: 14px;
    font-weight: 600;
    letter-spacing: -0.01em;
    transition: background var(--t) var(--ease), transform 80ms;
  }
  .launch:hover {
    background: #d3fb52;
  }
  .launch:active {
    transform: translateY(1px);
  }
  .launch span:not(.mono) {
    flex: 1;
    text-align: left;
  }
  .launch kbd {
    background: #0b0b0c1a;
    border-color: #0b0b0c33;
    color: var(--accent-ink);
  }
  .stop {
    background: transparent;
    color: var(--text);
    border-color: var(--line-2);
  }
  .stop:hover {
    background: var(--danger-dim);
    border-color: #ff5c5055;
    color: var(--danger);
  }
  .clock {
    font-size: 12px;
    color: var(--text-2);
  }
  .prep {
    background: var(--s2);
    border-color: var(--line-2);
    color: var(--text);
    font-size: 13px;
    font-weight: 500;
    min-width: 220px;
  }
  .fill {
    position: absolute;
    inset: 0 auto 0 0;
    background: var(--accent-dim);
    border-right: 1px solid var(--accent);
    transition: width 200ms linear;
  }
  .stage,
  .pct {
    position: relative;
  }
  .pct {
    font-size: 12px;
    color: var(--accent);
  }
</style>
