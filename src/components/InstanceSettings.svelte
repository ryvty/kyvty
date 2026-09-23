<script lang="ts">
  import { api, type Instance, type InstancePatch } from "../lib/api";
  import { app, fail, refreshInstances, t, toast } from "../lib/store.svelte";
  import Icon from "./Icon.svelte";
  import Toggle from "./Toggle.svelte";

  let { inst }: { inst: Instance } = $props();

  let name = $state("");
  let customMem = $state(false);
  let memory = $state(4096);
  let javaPath = $state("");
  let jvmArgs = $state("");
  let width = $state("");
  let height = $state("");
  let confirmName = $state("");

  $effect(() => {
    void inst.id;
    name = inst.name;
    customMem = inst.memoryMb != null;
    memory = inst.memoryMb ?? app.settings?.memoryMb ?? 4096;
    javaPath = inst.javaPath ?? "";
    jvmArgs = inst.jvmArgs ?? "";
    width = inst.width ? String(inst.width) : "";
    height = inst.height ? String(inst.height) : "";
    confirmName = "";
  });

  async function patch(p: InstancePatch) {
    try {
      await api.updateInstance(inst.id, p);
      await refreshInstances();
    } catch (e) {
      fail(e);
    }
  }

  async function browseJava() {
    const p = await api.pickJava();
    if (p) {
      javaPath = p;
      await patch({ javaPath: p });
    }
  }

  async function del() {
    try {
      await api.deleteInstance(inst.id);
      toast(t("toast.deleted", { name: inst.name }));
      app.instanceTab = "overview";
      await refreshInstances();
    } catch (e) {
      fail(e);
    }
  }

  const gb = (mb: number) => `${(mb / 1024).toFixed(mb % 1024 ? 1 : 0)} GB`;
  const size = (v: string) => (v.trim() ? Math.max(1, parseInt(v, 10) || 0) || null : null);
</script>

<div class="grid">
  <label class="field">
    <span>{t("inst.name")}</span>
    <input class="input" bind:value={name} onchange={() => patch({ name })} />
  </label>

  <div class="field">
    <span>{t("inst.memory")}</span>
    <div class="mem">
      <Toggle
        bind:checked={customMem}
        onchange={(v) => patch({ memoryMb: v ? memory : null })}
      />
      {#if customMem}
        <input
          type="range"
          min="1024"
          max="16384"
          step="512"
          bind:value={memory}
          style:--fill="{((memory - 1024) / (16384 - 1024)) * 100}%"
          onchange={() => patch({ memoryMb: memory })}
        />
        <span class="mono val">{gb(memory)}</span>
      {:else}
        <span class="muted">{t("inst.memoryDefault", { n: gb(app.settings?.memoryMb ?? 4096) })}</span>
      {/if}
    </div>
  </div>

  <div class="field">
    <span>{t("inst.java")}</span>
    <div class="row">
      <input
        class="input mono"
        placeholder={t("inst.javaAuto")}
        bind:value={javaPath}
        onchange={() => patch({ javaPath: javaPath || null })}
        spellcheck="false"
      />
      <button class="btn" onclick={browseJava}>{t("settings.javaBrowse")}</button>
    </div>
  </div>

  <label class="field">
    <span>{t("inst.jvmArgs")}</span>
    <textarea class="input" rows="2" bind:value={jvmArgs} onchange={() => patch({ jvmArgs: jvmArgs || null })} spellcheck="false"
    ></textarea>
  </label>

  <div class="field">
    <span>{t("inst.resolution")}</span>
    <div class="row res">
      <input class="input mono" placeholder="auto" bind:value={width} inputmode="numeric"
        onchange={() => patch({ width: size(width), height: size(height) })} />
      <span class="faint">×</span>
      <input class="input mono" placeholder="auto" bind:value={height} inputmode="numeric"
        onchange={() => patch({ width: size(width), height: size(height) })} />
    </div>
  </div>

  <div class="field inline">
    <span>{t("inst.pin")}</span>
    <Toggle checked={inst.pinned} onchange={(v) => patch({ pinned: v })} />
  </div>

  <div class="danger">
    <div>
      <strong>{t("inst.dangerZone")}</strong>
      <p>{t("inst.deleteHint")}</p>
    </div>
    <div class="row">
      <input class="input" placeholder={t("inst.deleteConfirm")} bind:value={confirmName} spellcheck="false" />
      <button class="btn danger" disabled={confirmName.trim() !== inst.name} onclick={del}>
        <Icon name="trash" size={14} />{t("common.delete")}
      </button>
    </div>
  </div>
</div>

<style>
  .grid {
    display: grid;
    gap: 18px;
    max-width: 560px;
  }
  .row {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .res .input {
    width: 90px;
  }
  .mem {
    display: flex;
    align-items: center;
    gap: 14px;
    height: 32px;
  }
  .val {
    width: 56px;
    text-align: right;
  }
  .inline {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .danger {
    margin-top: 10px;
    padding: 14px;
    border-radius: var(--r-lg);
    border: 1px solid #ff5c5033;
    display: grid;
    gap: 12px;
  }
  .danger strong {
    font-weight: 600;
  }
  .danger p {
    margin: 4px 0 0;
    font-size: 12px;
    color: var(--text-2);
  }
</style>
