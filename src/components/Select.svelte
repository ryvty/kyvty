<script lang="ts" generics="T">
  import Icon from "./Icon.svelte";

  type Option = { value: T; label: string; hint?: string };
  let {
    value = $bindable(),
    options,
    onchange,
    placeholder = "",
    searchable = false,
    width = "100%",
    disabled = false,
  }: {
    value: T;
    options: Option[];
    onchange?: (v: T) => void;
    placeholder?: string;
    searchable?: boolean;
    width?: string;
    disabled?: boolean;
  } = $props();

  let open = $state(false);
  let filter = $state("");
  let active = $state(0);
  let root: HTMLDivElement;
  let list: HTMLDivElement | undefined = $state();

  const current = $derived(options.find((o) => o.value === value));
  const shown = $derived(
    filter ? options.filter((o) => o.label.toLowerCase().includes(filter.toLowerCase())) : options,
  );

  function toggle() {
    if (disabled) return;
    open = !open;
    filter = "";
    active = Math.max(0, options.findIndex((o) => o.value === value));
    if (open) queueMicrotask(() => list?.querySelector(".sel")?.scrollIntoView({ block: "nearest" }));
  }

  function pick(o: Option) {
    value = o.value;
    onchange?.(o.value);
    open = false;
  }

  function key(e: KeyboardEvent) {
    if (!open) {
      if (e.key === "Enter" || e.key === " " || e.key === "ArrowDown") {
        e.preventDefault();
        toggle();
      }
      return;
    }
    if (e.key === "Escape") {
      open = false;
      e.stopPropagation();
    } else if (e.key === "ArrowDown") {
      active = Math.min(shown.length - 1, active + 1);
      e.preventDefault();
    } else if (e.key === "ArrowUp") {
      active = Math.max(0, active - 1);
      e.preventDefault();
    } else if (e.key === "Enter") {
      if (shown[active]) pick(shown[active]);
      e.preventDefault();
    }
    queueMicrotask(() => list?.querySelector(".act")?.scrollIntoView({ block: "nearest" }));
  }

  function outside(e: MouseEvent) {
    if (open && root && !root.contains(e.target as Node)) open = false;
  }
</script>

<svelte:window onmousedown={outside} />

<div class="select" bind:this={root} style:width onkeydown={key} role="presentation">
  <button type="button" class="trigger" class:open {disabled} onclick={toggle} aria-haspopup="listbox" aria-expanded={open}>
    <span class:ph={!current}>{current?.label ?? placeholder}</span>
    {#if current?.hint}<span class="hint-inline">{current.hint}</span>{/if}
    <Icon name="down" size={14} />
  </button>
  {#if open}
    <div class="pop" role="listbox">
      {#if searchable}
        <!-- svelte-ignore a11y_autofocus -->
        <input class="filter" placeholder="…" bind:value={filter} autofocus oninput={() => (active = 0)} />
      {/if}
      <div class="list" bind:this={list}>
        {#each shown as o, i (o.value)}
          <button
            type="button"
            role="option"
            aria-selected={o.value === value}
            class:sel={o.value === value}
            class:act={i === active}
            onmouseenter={() => (active = i)}
            onclick={() => pick(o)}
          >
            <span>{o.label}</span>
            {#if o.hint}<span class="h">{o.hint}</span>{/if}
          </button>
        {:else}
          <div class="empty">—</div>
        {/each}
      </div>
    </div>
  {/if}
</div>

<style>
  .select {
    position: relative;
  }
  .trigger {
    width: 100%;
    height: 32px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 8px 0 10px;
    border-radius: var(--r);
    border: 1px solid var(--line-2);
    background: var(--s1);
    text-align: left;
    color: var(--text);
    transition: border-color var(--t) var(--ease);
  }
  .trigger > span:first-child {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .trigger:hover,
  .trigger.open {
    border-color: var(--s4);
  }
  .trigger:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .ph {
    color: var(--text-3);
  }
  .hint-inline {
    font-family: var(--mono);
    font-size: 11px;
    color: var(--text-3);
  }
  .pop {
    position: absolute;
    z-index: 50;
    top: calc(100% + 4px);
    left: 0;
    right: 0;
    min-width: 180px;
    background: var(--s2);
    border: 1px solid var(--line-2);
    border-radius: var(--r);
    box-shadow: 0 12px 32px #0009;
    padding: 4px;
    animation: rise 120ms var(--ease);
  }
  .filter {
    width: 100%;
    height: 28px;
    margin-bottom: 4px;
    padding: 0 8px;
    border-radius: 4px;
    border: 1px solid var(--line-2);
    background: var(--s1);
    outline: none;
    user-select: text;
  }
  .list {
    max-height: 280px;
    overflow: auto;
  }
  .list button {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    height: 28px;
    padding: 0 8px;
    border: 0;
    border-radius: 4px;
    background: transparent;
    text-align: left;
    color: var(--text-2);
  }
  .list button.act {
    background: var(--s3);
    color: var(--text);
  }
  .list button.sel {
    color: var(--accent);
  }
  .h {
    font-family: var(--mono);
    font-size: 11px;
    color: var(--text-3);
  }
  .empty {
    padding: 8px;
    color: var(--text-3);
  }
</style>
