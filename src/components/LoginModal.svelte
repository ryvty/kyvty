<script lang="ts">
  import { api, errCode, errText } from "../lib/api";
  import { app, refreshAccounts, t, toast } from "../lib/store.svelte";
  import Glyph from "./Glyph.svelte";
  import Modal from "./Modal.svelte";

  let login = $state("");
  let password = $state("");
  let totp = $state("");
  let needTotp = $state(false);
  let busy = $state(false);
  let error = $state("");

  $effect(() => {
    if (!app.login) {
      password = "";
      totp = "";
      needTotp = false;
      error = "";
    }
  });

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (busy || !login.trim() || !password) return;
    busy = true;
    error = "";
    try {
      const acc = await api.login(login, password, needTotp ? totp : null);
      await refreshAccounts();
      app.login = false;
      toast(t("toast.signedIn", { name: acc.name }));
    } catch (err) {
      if (errCode(err) === "2fa") {
        needTotp = true;
        queueMicrotask(() => document.getElementById("totp")?.focus());
      } else {
        error = errText(err);
      }
    } finally {
      busy = false;
    }
  }
</script>

<Modal bind:open={app.login} width={380}>
  <form onsubmit={submit}>
    <div class="head">
      <Glyph size={22} />
      <div>
        <h2>{t("account.signInTitle")}</h2>
        <p>{t("account.signInHint")}</p>
      </div>
    </div>

    <label class="field">
      <span>{t("account.login")}</span>
      <!-- svelte-ignore a11y_autofocus -->
      <input class="input" bind:value={login} autocomplete="username" spellcheck="false" autofocus />
    </label>
    <label class="field">
      <span>{t("account.password")}</span>
      <input class="input" type="password" bind:value={password} autocomplete="current-password" />
    </label>
    {#if needTotp}
      <label class="field">
        <span>{t("account.totp")}</span>
        <input
          id="totp"
          class="input mono"
          bind:value={totp}
          inputmode="numeric"
          maxlength="8"
          autocomplete="one-time-code"
        />
        <span class="hint">{t("account.totpHint")}</span>
      </label>
    {/if}

    {#if error}<div class="error">{error}</div>{/if}

    <div class="actions">
      <button type="button" class="link" onclick={() => api.openUrl("https://account.ely.by/register")}>
        {t("account.create")}
      </button>
      <button class="btn primary" disabled={busy || !login.trim() || !password || (needTotp && totp.length < 6)}>
        {busy ? t("common.loading") : t("account.signIn")}
      </button>
    </div>
  </form>
</Modal>

<style>
  form {
    display: grid;
    gap: 14px;
    padding: 20px;
  }
  .head {
    display: flex;
    gap: 12px;
    align-items: flex-start;
    margin-bottom: 4px;
  }
  h2 {
    margin: 0 0 4px;
    font-size: 15px;
    font-weight: 600;
    letter-spacing: -0.01em;
  }
  p {
    margin: 0;
    color: var(--text-2);
    font-size: 12px;
  }
  .error {
    padding: 8px 10px;
    border-radius: var(--r);
    background: var(--danger-dim);
    color: var(--danger);
    font-size: 12px;
    user-select: text;
  }
  .actions {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-top: 4px;
  }
  .link {
    border: 0;
    background: none;
    padding: 0;
    color: var(--text-3);
    font-size: 12px;
    text-align: left;
  }
  .link:hover {
    color: var(--text);
  }
</style>
