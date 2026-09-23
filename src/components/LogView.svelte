<script lang="ts">
  import { api, type Instance } from "../lib/api";
  import { app, t, toast } from "../lib/store.svelte";
  import Icon from "./Icon.svelte";
  import Toggle from "./Toggle.svelte";

  let { inst }: { inst: Instance } = $props();

  let filter = $state("");
  let follow = $state(true);
  let errorsOnly = $state(false);
  let box: HTMLDivElement | undefined = $state();

  $effect(() => {
    const id = inst.id;
    if (!app.logs[id]) {
      api.logs(id).then((l) => {
        if (!app.logs[id]) app.logs[id] = l;
      });
    }
  });

  const lines = $derived.by(() => {
    const all = app.logs[inst.id] ?? [];
    const f = filter.trim().toLowerCase();
    let out = all;
    if (errorsOnly) out = out.filter((l) => l.level === "WARN" || l.level === "ERROR");
    if (f) out = out.filter((l) => l.message.toLowerCase().includes(f));
    return out.length > 2000 ? out.slice(out.length - 2000) : out;
  });

  $effect(() => {
    void lines.length;
    if (follow && box) queueMicrotask(() => box && (box.scrollTop = box.scrollHeight));
  });

  function time(ms: number | null) {
    if (!ms) return "";
    const d = new Date(ms);
    return d.toTimeString().slice(0, 8);
  }

  async function copy() {
    await navigator.clipboard.writeText(lines.map((l) => l.message).join("\n"));
    toast(t("common.copied"));
  }
</script>

<div class="bar">
  <input class="input filter" placeholder={t("logs.filter")} bind:value={filter} spellcheck="false" />
  <label class="opt"><Toggle bind:checked={errorsOnly} />{t("logs.errorsOnly")}</label>
  <label class="opt"><Toggle bind:checked={follow} />{t("logs.follow")}</label>
  <div class="grow"></div>
  <button class="btn sm" onclick={copy} disabled={!lines.length}><Icon name="terminal" size={13} />{t("common.copy")}</button>
  <button class="btn sm ghost icon" onclick={() => api.openFolder(inst.id, "logs")} title="logs">
    <Icon name="folder" size={14} />
  </button>
</div>

<div
  class="log mono"
  bind:this={box}
  onscroll={() => {
    if (!box) return;
    const atBottom = box.scrollHeight - box.scrollTop - box.clientHeight < 24;
    if (follow !== atBottom) follow = atBottom;
  }}
>
  {#each lines as l, i (i)}
    <div class="ln {l.level}">
      <span class="tm">{time(l.time)}</span>
      <span class="msg">{l.message}</span>
    </div>
  {:else}
    <div class="empty">{t("logs.empty")}</div>
  {/each}
</div>

<style>
  .bar {
    display: flex;
    align-items: center;
    gap: 14px;
    margin-bottom: 12px;
  }
  .filter {
    width: 220px;
    height: 28px;
  }
  .opt {
    display: flex;
    align-items: center;
    gap: 7px;
    color: var(--text-2);
    font-size: 12px;
  }
  .grow {
    flex: 1;
  }
  .log {
    height: calc(100vh - 290px);
    min-height: 240px;
    overflow: auto;
    padding: 10px 0;
    border-radius: var(--r-lg);
    border: 1px solid var(--line);
    background: #08080a;
    font-size: 11.5px;
    line-height: 1.55;
    user-select: text;
    cursor: text;
  }
  .ln {
    display: flex;
    gap: 12px;
    padding: 0 14px;
    content-visibility: auto;
    contain-intrinsic-size: auto 18px;
  }
  .ln:hover {
    background: var(--s1);
  }
  .tm {
    flex: none;
    width: 58px;
    color: var(--text-3);
  }
  .msg {
    white-space: pre-wrap;
    word-break: break-word;
    color: var(--text-2);
  }
  .WARN .msg {
    color: var(--warn);
  }
  .ERROR .msg {
    color: var(--danger);
  }
  .DEBUG .msg,
  .TRACE .msg {
    color: var(--text-3);
  }
  .empty {
    padding: 14px;
    color: var(--text-3);
    font-family: var(--font);
  }
</style>
