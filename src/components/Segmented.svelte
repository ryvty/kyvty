<script lang="ts" generics="T extends string">
  let {
    value = $bindable(),
    options,
    onchange,
    size = "md",
  }: {
    value: T;
    options: { value: T; label: string }[];
    onchange?: (v: T) => void;
    size?: "sm" | "md";
  } = $props();
</script>

<div class="seg" class:sm={size === "sm"} role="tablist">
  {#each options as o (o.value)}
    <button
      type="button"
      role="tab"
      aria-selected={value === o.value}
      class:active={value === o.value}
      onclick={() => {
        value = o.value;
        onchange?.(o.value);
      }}>{o.label}</button
    >
  {/each}
</div>

<style>
  .seg {
    display: inline-flex;
    padding: 2px;
    gap: 2px;
    border-radius: var(--r);
    background: var(--s1);
    border: 1px solid var(--line);
  }
  button {
    height: 26px;
    padding: 0 11px;
    border: 0;
    border-radius: 4px;
    background: transparent;
    color: var(--text-2);
    font-weight: 500;
    white-space: nowrap;
    transition: background var(--t) var(--ease), color var(--t) var(--ease);
  }
  button:hover {
    color: var(--text);
  }
  .active {
    background: var(--s3);
    color: var(--text);
    box-shadow: inset 0 0 0 1px var(--line-2);
  }
  .sm button {
    height: 22px;
    padding: 0 8px;
    font-size: 12px;
  }
</style>
