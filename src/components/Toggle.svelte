<script lang="ts">
  let {
    checked = $bindable(false),
    onchange,
    label = "",
  }: { checked?: boolean; onchange?: (v: boolean) => void; label?: string } = $props();
</script>

<button
  type="button"
  role="switch"
  aria-checked={checked}
  aria-label={label || undefined}
  title={label || undefined}
  class="toggle"
  class:on={checked}
  onclick={() => {
    checked = !checked;
    onchange?.(checked);
  }}
>
  <span></span>
</button>

<style>
  .toggle {
    width: 30px;
    height: 18px;
    border-radius: 18px;
    border: 1px solid var(--line-2);
    background: var(--s2);
    padding: 0;
    position: relative;
    flex: none;
    transition: background var(--t) var(--ease), border-color var(--t) var(--ease);
  }
  span {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: var(--text-3);
    transition: transform var(--t) var(--ease), background var(--t) var(--ease);
  }
  .on {
    background: var(--accent);
    border-color: var(--accent);
  }
  .on span {
    transform: translateX(12px);
    background: var(--accent-ink);
  }
</style>
