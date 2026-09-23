<script lang="ts">
  import { api, LOADER_NAMES, LOADERS, type Loader } from "../lib/api";
  import { fuzzy } from "../lib/format";
  import type { IconName } from "../lib/icons";
  import { app, fail, go, importPack, launch, refreshInstances, t, toast } from "../lib/store.svelte";
  import Icon from "./Icon.svelte";

  interface Item {
    id: string;
    icon: IconName;
    title: string;
    sub?: string;
    hint?: string;
    score: number;
    run: () => void | Promise<void>;
  }

  let q = $state("");
  let active = $state(0);
  let input: HTMLInputElement | undefined = $state();
  let list: HTMLDivElement | undefined = $state();

  $effect(() => {
    if (app.palette) {
      q = "";
      active = 0;
      queueMicrotask(() => input?.focus());
    }
  });

  const items = $derived.by(() => {
    const out: Item[] = [];
    const query = q.trim();

    for (const i of app.instances) {
      const s = fuzzy(query, `${i.name} ${i.mcVersion} ${i.loader}`);
      if (s > 0)
        out.push({
          id: `play:${i.id}`,
          icon: "play",
          title: t("palette.play", { name: i.name }),
          sub: `${i.mcVersion} · ${LOADER_NAMES[i.loader]}`,
          hint: "↵",
          score: s + 5,
          run: () => {
            app.selected = i.id;
            go("play");
            void launch(i.id);
          },
        });
    }

    const screens: [string, IconName, () => void, string][] = [
      [t("nav.play"), "play", () => go("play"), "Ctrl 1"],
      [t("nav.new"), "plus", () => go("new"), "Ctrl 2"],
      [t("nav.browse"), "cube", () => go("browse"), "Ctrl 3"],
      [t("nav.skins"), "person", () => go("skins"), "Ctrl 4"],
      [t("nav.settings"), "gear", () => go("settings"), "Ctrl ,"],
      [t("play.import"), "import", async () => {
        app.palette = false;
        const p = await api.pickMrpack();
        if (p) await importPack(p);
      }, ""],
      [t("settings.openData"), "folder", () => void api.openFolder(null), ""],
    ];
    for (const [name, icon, run, hint] of screens) {
      const s = fuzzy(query, name);
      if (s > 0) out.push({ id: `go:${name}`, icon, title: query ? name : t("palette.go", { name }), hint, score: s, run });
    }

    const m = query.match(/^(\d+\.\d+(?:\.\d+)?|\d{2}w\d{2}[a-z])(?:\s+(\w+))?$/i);
    if (m) {
      const mc = m[1];
      const word = (m[2] ?? "vanilla").toLowerCase();
      const loader = LOADERS.find((l) => l.startsWith(word)) as Loader | undefined;
      if (loader)
        out.push({
          id: "create",
          icon: "plus",
          title: t("palette.create", { mc, loader: LOADER_NAMES[loader] }),
          score: 2000,
          run: async () => {
            try {
              const inst = await api.createInstance({ name: "", mcVersion: mc, loader, loaderVersion: null });
              await refreshInstances();
              app.selected = inst.id;
              go("play");
              toast(t("toast.created", { name: inst.name }));
            } catch (e) {
              fail(e);
            }
          },
        });
    }
    if (/^[A-Za-z0-9_\-]{2,32}$/.test(query)) {
      out.push({
        id: "skin",
        icon: "person",
        title: t("palette.skin", { name: query }),
        score: 1,
        run: () => {
          app.skinQuery = query;
          go("skins");
        },
      });
    }
    if (query.length > 1) {
      out.push({
        id: "search",
        icon: "search",
        title: t("palette.search", { q: query }),
        score: 0.5,
        run: () => {
          app.browsePreset = { query };
          go("browse");
        },
      });
    }
    return out.sort((a, b) => b.score - a.score).slice(0, 12);
  });

  function key(e: KeyboardEvent) {
    if (e.key === "ArrowDown") {
      active = Math.min(items.length - 1, active + 1);
      e.preventDefault();
    } else if (e.key === "ArrowUp") {
      active = Math.max(0, active - 1);
      e.preventDefault();
    } else if (e.key === "Enter") {
      e.preventDefault();
      const it = items[active];
      if (it) {
        app.palette = false;
        void it.run();
      }
    } else if (e.key === "Escape") {
      app.palette = false;
    }
    queueMicrotask(() => list?.querySelector(".act")?.scrollIntoView({ block: "nearest" }));
  }
</script>

{#if app.palette}
  <div class="scrim" role="presentation" onmousedown={(e) => e.target === e.currentTarget && (app.palette = false)}>
    <div class="pal" role="dialog" aria-modal="true">
      <div class="top">
        <Icon name="search" size={15} />
        <input
          bind:this={input}
          bind:value={q}
          placeholder={t("palette.placeholder")}
          onkeydown={key}
          oninput={() => (active = 0)}
          spellcheck="false"
        />
        <kbd>Esc</kbd>
      </div>
      <div class="list" bind:this={list}>
        {#each items as it, i (it.id)}
          <button
            class:act={i === active}
            onmouseenter={() => (active = i)}
            onclick={() => {
              app.palette = false;
              void it.run();
            }}
          >
            <Icon name={it.icon} size={14} />
            <span class="title">{it.title}</span>
            {#if it.sub}<span class="sub mono">{it.sub}</span>{/if}
            {#if it.hint}<kbd>{it.hint}</kbd>{/if}
          </button>
        {:else}
          <div class="empty">{t("palette.empty")}</div>
        {/each}
      </div>
    </div>
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 150;
    background: #0009;
    display: grid;
    place-items: start center;
    padding-top: 14vh;
  }
  .pal {
    width: 560px;
    max-width: calc(100vw - 32px);
    background: var(--s1);
    border: 1px solid var(--line-2);
    border-radius: var(--r-lg);
    box-shadow: 0 30px 80px #000d;
    overflow: hidden;
    animation: rise 140ms var(--ease);
  }
  .top {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 14px;
    height: 48px;
    border-bottom: 1px solid var(--line);
    color: var(--text-3);
  }
  input {
    flex: 1;
    border: 0;
    outline: none;
    background: transparent;
    font-size: 14px;
    color: var(--text);
    user-select: text;
  }
  input::placeholder {
    color: var(--text-3);
  }
  .list {
    max-height: 360px;
    overflow: auto;
    padding: 6px;
  }
  .list button {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 36px;
    padding: 0 10px;
    border: 0;
    border-radius: var(--r);
    background: transparent;
    color: var(--text-2);
    text-align: left;
  }
  .list button.act {
    background: var(--s3);
    color: var(--text);
  }
  .list button.act :global(svg) {
    color: var(--accent);
  }
  .title {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .sub {
    font-size: 11px;
    color: var(--text-3);
  }
  .empty {
    padding: 18px;
    text-align: center;
    color: var(--text-3);
  }
</style>
