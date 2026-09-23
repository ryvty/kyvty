<script lang="ts">
  import { app } from "../lib/store.svelte";
  import Icon from "./Icon.svelte";
</script>

<div class="toasts" aria-live="polite">
  {#each app.toasts as t (t.id)}
    <div class="toast {t.kind}">
      <Icon name={t.kind === "error" ? "warn" : t.kind === "info" ? "info" : "check"} size={14} />
      <span>{t.text}</span>
    </div>
  {/each}
</div>

<style>
  .toasts {
    position: fixed;
    right: 16px;
    bottom: 16px;
    z-index: 200;
    display: grid;
    gap: 8px;
    justify-items: end;
    pointer-events: none;
  }
  .toast {
    display: flex;
    align-items: flex-start;
    gap: 9px;
    max-width: 380px;
    padding: 9px 12px;
    border-radius: var(--r);
    background: var(--s2);
    border: 1px solid var(--line-2);
    box-shadow: 0 10px 30px #0008;
    animation: rise 160ms var(--ease);
    white-space: pre-line;
    user-select: text;
    pointer-events: auto;
  }
  .toast :global(svg) {
    margin-top: 1.5px;
  }
  .ok :global(svg) {
    color: var(--accent);
  }
  .error {
    border-color: #ff5c5044;
  }
  .error :global(svg) {
    color: var(--danger);
  }
  .info :global(svg) {
    color: var(--text-2);
  }
</style>
