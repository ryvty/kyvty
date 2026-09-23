<script lang="ts">
  import type { Snippet } from "svelte";

  let { open = $bindable(false), width = 420, children }: { open?: boolean; width?: number; children: Snippet } = $props();
</script>

<svelte:window
  onkeydown={(e) => {
    if (open && e.key === "Escape") {
      e.stopPropagation();
      open = false;
    }
  }}
/>

{#if open}
  <div class="scrim" role="presentation" onmousedown={(e) => e.target === e.currentTarget && (open = false)}>
    <div class="modal" style:width="{width}px" role="dialog" aria-modal="true">
      {@render children()}
    </div>
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 100;
    background: #000000a6;
    display: grid;
    place-items: start center;
    padding-top: 12vh;
    animation: fade 120ms var(--ease);
  }
  .modal {
    max-width: calc(100vw - 32px);
    background: var(--s1);
    border: 1px solid var(--line-2);
    border-radius: var(--r-lg);
    box-shadow: 0 24px 64px #000c;
    animation: rise 160ms var(--ease);
    overflow: hidden;
  }
  @keyframes fade {
    from {
      opacity: 0;
    }
  }
</style>
