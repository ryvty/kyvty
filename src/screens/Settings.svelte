<script lang="ts">
  import { api, type SystemJava } from "../lib/api";
  import { app, fail, refreshAccounts, saveSettings, t } from "../lib/store.svelte";
  import Glyph from "../components/Glyph.svelte";
  import Head from "../components/Head.svelte";
  import Icon from "../components/Icon.svelte";
  import Segmented from "../components/Segmented.svelte";
  import Toggle from "../components/Toggle.svelte";

  const s = $derived(app.settings);
  let memory = $state(app.settings?.memoryMb ?? 4096);
  let jvm = $state(app.settings?.jvmArgs ?? "");
  let javas = $state<SystemJava[] | null>(null);
  let detecting = $state(false);

  const gb = (mb: number) => `${(mb / 1024).toFixed(mb % 1024 ? 1 : 0)} GB`;

  async function detect() {
    detecting = true;
    javas = await api.detectJava().catch(() => []);
    detecting = false;
  }

  async function browse() {
    const p = await api.pickJava();
    if (p) await saveSettings({ javaPath: p });
  }

  async function signOut(uuid: string) {
    try {
      await api.removeAccount(uuid);
      await refreshAccounts();
    } catch (e) {
      fail(e);
    }
  }

  async function use(uuid: string) {
    await api.selectAccount(uuid);
    await refreshAccounts();
  }

  const shortcuts: [string, string][] = [
    ["Ctrl K", "key.palette"],
    ["Enter", "key.launch"],
    ["Ctrl 1–4", "nav.play"],
    ["Ctrl ,", "nav.settings"],
  ];
</script>

{#if s}
  <div class="page scroll">
    <div class="inner">
      <h1>{t("settings.title")}</h1>

      <section>
        <div class="sh">
          <span class="label">{t("settings.accounts")}</span>
          <button class="btn sm" onclick={() => (app.login = true)}><Icon name="plus" size={13} />{t("account.add")}</button>
        </div>
        <div class="card">
          {#each app.accounts.accounts as a (a.uuid)}
            {@const active = a.uuid === (app.accounts.selected ?? app.accounts.accounts[0]?.uuid)}
            <div class="acc">
              <Head skin={app.skins[a.name.toLowerCase()]?.skin} size={28} />
              <div class="grow">
                <div class="an">{a.name}</div>
                <div class="faint mono tiny">ely.by · {a.uuid.slice(0, 8)}</div>
              </div>
              {#if active}
                <span class="tag accent">{t("account.active")}</span>
              {:else}
                <button class="btn sm" onclick={() => use(a.uuid)}>{t("account.use")}</button>
              {/if}
              <button class="btn sm ghost" onclick={() => signOut(a.uuid)}>{t("account.remove")}</button>
            </div>
          {:else}
            <div class="acc empty">
              <span class="muted">{t("account.none")}</span>
              <button class="btn sm primary" onclick={() => (app.login = true)}>{t("account.signIn")}</button>
            </div>
          {/each}
        </div>
      </section>

      <section>
        <span class="label">{t("settings.game")}</span>
        <div class="card">
          <div class="item">
            <div class="grow">
              <div>{t("settings.memory")}</div>
              <div class="hint">{t("settings.memoryHint")}</div>
            </div>
            <div class="mem">
              <input
                type="range"
                min="1024"
                max="32768"
                step="512"
                bind:value={memory}
                style:--fill="{((memory - 1024) / (32768 - 1024)) * 100}%"
                onchange={() => saveSettings({ memoryMb: memory })}
              />
              <span class="mono val">{gb(memory)}</span>
            </div>
          </div>
          <div class="item">
            <div class="grow">
              <div>{t("settings.flags")}</div>
              <div class="hint">{t("settings.flagsHint")}</div>
            </div>
            <Toggle checked={s.optimizedFlags} onchange={(v) => saveSettings({ optimizedFlags: v })} />
          </div>
          <div class="item col">
            <div>{t("settings.jvmArgs")}</div>
            <textarea class="input" rows="2" bind:value={jvm} onchange={() => saveSettings({ jvmArgs: jvm })}
              placeholder="-XX:+UseZGC" spellcheck="false"></textarea>
          </div>
        </div>
      </section>

      <section>
        <span class="label">{t("settings.java")}</span>
        <div class="card">
          <div class="item">
            <div class="grow">
              <div>{s.javaPath ? s.javaPath : t("settings.javaAuto")}</div>
              <div class="hint">{t("settings.javaAutoHint")}</div>
            </div>
            {#if s.javaPath}
              <button class="btn sm" onclick={() => saveSettings({ javaPath: null })}>{t("settings.javaAuto")}</button>
            {/if}
            <button class="btn sm" onclick={browse}>{t("settings.javaBrowse")}</button>
            <button class="btn sm" disabled={detecting} onclick={detect}>
              <Icon name="search" size={13} />{t("settings.javaDetect")}
            </button>
          </div>
          {#if javas}
            {#each javas as j (j.path)}
              <button class="java" class:sel={s.javaPath === j.path} onclick={() => saveSettings({ javaPath: j.path })}>
                <span class="tag mono">{j.major}</span>
                <span class="mono path">{j.path}</span>
                <span class="faint mono tiny">{j.version}</span>
              </button>
            {:else}
              <div class="item faint">{t("common.none")}</div>
            {/each}
          {/if}
        </div>
      </section>

      <section>
        <span class="label">{t("settings.launcher")}</span>
        <div class="card">
          <div class="item">
            <div class="grow">{t("settings.language")}</div>
            <Segmented
              size="sm"
              value={s.language || app.lang}
              options={[
                { value: "en", label: "English" },
                { value: "ru", label: "Русский" },
              ]}
              onchange={(v) => saveSettings({ language: v })}
            />
          </div>
          <div class="item">
            <div class="grow">{t("settings.hide")}</div>
            <Toggle checked={s.hideOnLaunch} onchange={(v) => saveSettings({ hideOnLaunch: v })} />
          </div>
          <div class="item">
            <div class="grow">
              <div>{t("settings.parallel")}</div>
              <div class="hint">{t("settings.parallelHint")}</div>
            </div>
            <Segmented
              size="sm"
              value={String(s.concurrency)}
              options={["16", "32", "48", "64", "96"].map((n) => ({ value: n, label: n }))}
              onchange={(v) => saveSettings({ concurrency: Number(v) })}
            />
          </div>
        </div>
      </section>

      <section>
        <span class="label">{t("settings.storage")}</span>
        <div class="card">
          <div class="item">
            <div class="grow mono path">{app.info?.dataDir}</div>
            <button class="btn sm" onclick={() => api.openFolder(null)}>
              <Icon name="folder" size={13} />{t("settings.openData")}
            </button>
          </div>
        </div>
      </section>

      <section>
        <span class="label">{t("settings.shortcuts")}</span>
        <div class="card keys">
          {#each shortcuts as [k, label]}
            <div class="item">
              <div class="grow muted">{t(label as never)}</div>
              <kbd>{k}</kbd>
            </div>
          {/each}
        </div>
      </section>

      <footer>
        <Glyph size={18} />
        <span class="mono">doza {app.info?.version}</span>
        <span class="faint">·</span>
        <button class="lnk" onclick={() => api.openUrl("https://ely.by")}>ely.by</button>
        <button class="lnk" onclick={() => api.openUrl("https://modrinth.com")}>modrinth</button>
      </footer>
    </div>
  </div>
{/if}

<style>
  .page {
    height: 100%;
  }
  .inner {
    max-width: 680px;
    margin: 0 auto;
    padding: 28px 28px 48px;
    display: grid;
    gap: 26px;
  }
  h1 {
    margin: 0;
    font-size: 20px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  section {
    display: grid;
    gap: 10px;
  }
  .sh {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .card {
    border: 1px solid var(--line);
    border-radius: var(--r-lg);
    overflow: hidden;
  }
  .item,
  .acc {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 14px;
    border-bottom: 1px solid var(--line);
    min-height: 52px;
  }
  .item:last-child,
  .acc:last-child {
    border-bottom: 0;
  }
  .item.col {
    flex-direction: column;
    align-items: stretch;
    gap: 8px;
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .an {
    font-weight: 500;
  }
  .tiny {
    font-size: 11px;
  }
  .empty {
    justify-content: space-between;
  }
  .mem {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 260px;
  }
  .val {
    width: 52px;
    text-align: right;
  }
  .java {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 14px;
    border: 0;
    border-bottom: 1px solid var(--line);
    background: transparent;
    text-align: left;
    color: var(--text-2);
  }
  .java:hover {
    background: var(--s1);
  }
  .java.sel {
    color: var(--text);
    box-shadow: inset 2px 0 0 var(--accent);
  }
  .path {
    flex: 1;
    min-width: 0;
    font-size: 12px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    user-select: text;
  }
  .keys .item {
    min-height: 42px;
  }
  footer {
    display: flex;
    align-items: center;
    gap: 10px;
    color: var(--text-2);
    font-size: 12px;
  }
  .lnk {
    border: 0;
    background: none;
    padding: 0;
    color: var(--text-3);
    font-size: 12px;
  }
  .lnk:hover {
    color: var(--text);
  }
</style>
