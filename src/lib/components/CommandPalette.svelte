<script lang="ts">
  import { tick } from "svelte";
  import {
    catalogSearch,
    toCatalogueTitle,
    type CatalogueTitle,
  } from "../api";
  import { catalogue } from "../data/catalogue.svelte";
  import { titles as demoTitles } from "../data/demo";
  import { router } from "../router.svelte";
  import { flattenResults, searchLocal, type SearchHit } from "../search";
  import { app } from "../state/app.svelte";
  import { browsePool } from "../state/browse.svelte";
  import type { Title } from "../types";
  import Icon from "./Icon.svelte";

  let inputEl: HTMLInputElement | undefined = $state();
  let query = $state("");
  let selected = $state(0);
  let remoteTitles = $state<CatalogueTitle[]>([]);
  let remoteState = $state<"idle" | "loading" | "ready">("idle");
  let previousFocus: HTMLElement | null = null;
  let wasOpen = false;
  let searchSeq = 0;
  let searchTimer: ReturnType<typeof setTimeout> | null = null;

  const pool = $derived.by(() => {
    const base: Title[] =
      catalogue.titles.length > 0
        ? catalogue.titles
        : app.demo
          ? demoTitles
          : [];
    const seen = new Set<string>();
    const merged: Title[] = [];
    for (const title of [...base, ...browsePool.titles, ...remoteTitles]) {
      if (seen.has(title.id)) continue;
      seen.add(title.id);
      merged.push(title);
    }
    return merged;
  });
  const results = $derived(searchLocal(query, pool));
  const flat = $derived(flattenResults(results));

  const open = $derived(app.paletteOpen);
  const activeDescendant = $derived(
    flat.length > 0 ? `palette-option-${selected}` : undefined,
  );

  $effect(() => {
    const value = query;
    const trimmed = value.trim();
    const shouldSearch = open && !app.demo && trimmed.length >= 2;
    const seq = ++searchSeq;

    if (searchTimer !== null) {
      clearTimeout(searchTimer);
      searchTimer = null;
    }
    if (!shouldSearch) {
      remoteTitles = [];
      remoteState = "idle";
      return;
    }

    remoteTitles = [];
    remoteState = "loading";
    searchTimer = setTimeout(() => {
      searchTimer = null;
      void catalogSearch({ query: trimmed })
        .then((page) => {
          if (seq !== searchSeq) return;
          remoteTitles = page.items.map(toCatalogueTitle);
          remoteState = "ready";
        })
        .catch(() => {
          if (seq !== searchSeq) return;
          remoteTitles = [];
          remoteState = "ready";
        });
    }, 220);

    return () => {
      if (searchTimer !== null) {
        clearTimeout(searchTimer);
        searchTimer = null;
      }
    };
  });

  $effect(() => {
    if (open && !wasOpen) {
      previousFocus =
        document.activeElement instanceof HTMLElement
          ? document.activeElement
          : null;
      query = "";
      selected = 0;
      void tick().then(() => inputEl?.focus());
    }
    if (!open && wasOpen) {
      void tick().then(() => previousFocus?.focus());
    }
    wasOpen = open;
  });

  $effect(() => {
    query;
    selected = 0;
  });

  $effect(() => {
    const length = flat.length;
    if (selected > length - 1) {
      selected = Math.max(0, length - 1);
    }
  });

  $effect(() => {
    if (!open) return;
    const index = selected;
    void tick().then(() => {
      document
        .querySelector(`[data-palette-index="${index}"]`)
        ?.scrollIntoView({ block: "nearest" });
    });
  });

  function close(): void {
    app.paletteOpen = false;
  }

  function go(hit: SearchHit): void {
    const trimmed = query.trim();
    close();
    if (hit.id === "go-search" && trimmed.length > 0) {
      router.navigate(`/search?q=${encodeURIComponent(trimmed)}`);
      return;
    }
    router.navigate(hit.path);
  }

  function onKeydown(event: KeyboardEvent): void {
    if (event.key === "Escape") {
      event.preventDefault();
      close();
      return;
    }
    if (event.key === "Tab") {
      event.preventDefault();
      inputEl?.focus();
      return;
    }
    if (event.key === "ArrowDown") {
      event.preventDefault();
      if (flat.length === 0) return;
      selected = (selected + 1) % flat.length;
      return;
    }
    if (event.key === "ArrowUp") {
      event.preventDefault();
      if (flat.length === 0) return;
      selected = (selected - 1 + flat.length) % flat.length;
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      const hit = flat[selected];
      if (hit) go(hit);
    }
  }

  function resultIcon(hit: SearchHit): "arrow-right" | "film" | "tv" | "sparkles" {
    if (hit.kind === "action") return "arrow-right";
    if (hit.title?.kind === "series") return "tv";
    if (hit.title?.kind === "anime") return "sparkles";
    return "film";
  }

  function indexOfAction(index: number): number {
    return index;
  }

  function indexOfTitle(index: number): number {
    return results.actions.length + index;
  }
</script>

{#if open}
  <div
    class="backdrop"
    role="presentation"
    onclick={close}
  >
    <div
      class="palette"
      role="dialog"
      aria-modal="true"
      aria-labelledby="palette-title"
      aria-describedby="palette-hint"
      tabindex="-1"
      onclick={(event) => event.stopPropagation()}
      onkeydown={onKeydown}
    >
      <h2 class="sr-only" id="palette-title">Search Marquee</h2>

      <div class="search-row">
        <Icon name="search" size={19} />
        <label class="sr-only" for="palette-input">Search titles and actions</label>
        <input
          id="palette-input"
          bind:this={inputEl}
          bind:value={query}
          role="combobox"
          aria-autocomplete="list"
          aria-expanded="true"
          aria-controls="palette-results"
          aria-activedescendant={activeDescendant}
          placeholder="Search titles and actions"
          autocomplete="off"
          spellcheck="false"
        />
        <kbd>Esc</kbd>
      </div>

      <div class="results" id="palette-results" role="listbox" aria-label="Search results">
        {#if flat.length === 0 && remoteState === "loading"}
          <div class="no-results">
            <span class="no-icon"><Icon name="search" size={22} /></span>
            <div>
              <h3>Searching TMDB...</h3>
              <p>Looking past the titles loaded on Home.</p>
            </div>
          </div>
        {:else if flat.length === 0}
          <div class="no-results">
            <span class="no-icon"><Icon name="search" size={22} /></span>
            <div>
              <h3>No matches for "{query}"</h3>
              <p>Try a title, genre, year or an action like Settings. Search covers your library and TMDB.</p>
            </div>
          </div>
        {:else}
          {#if results.actions.length > 0}
            <div class="group" role="group" aria-labelledby="palette-actions-label">
              <p class="group-label" id="palette-actions-label">
                {query.trim() ? "Actions" : "Jump to"}
              </p>
              {#each results.actions as hit, index (hit.id)}
                {@const flatIndex = indexOfAction(index)}
                <button
                  class="hit"
                  class:selected={flatIndex === selected}
                  role="option"
                  tabindex="-1"
                  id={`palette-option-${flatIndex}`}
                  data-palette-index={flatIndex}
                  aria-selected={flatIndex === selected}
                  onmouseenter={() => {
                    selected = flatIndex;
                  }}
                  onclick={() => go(hit)}
                >
                  <span class="hit-icon"><Icon name={resultIcon(hit)} size={17} /></span>
                  <span class="hit-copy">
                    <span class="hit-label">{hit.label}</span>
                    <span class="hit-meta">{hit.meta}</span>
                  </span>
                  <span class="hit-badge">{hit.badge}</span>
                  <span class="hit-arrow"><Icon name="arrow-right" size={15} /></span>
                </button>
              {/each}
            </div>
          {/if}

          {#if results.titles.length > 0}
            <div class="group" role="group" aria-labelledby="palette-titles-label">
              <p class="group-label" id="palette-titles-label">
                {query.trim() ? "Titles" : "Start with"}
              </p>
              {#each results.titles as hit, index (hit.id)}
                {@const flatIndex = indexOfTitle(index)}
                <button
                  class="hit"
                  class:selected={flatIndex === selected}
                  role="option"
                  tabindex="-1"
                  id={`palette-option-${flatIndex}`}
                  data-palette-index={flatIndex}
                  aria-selected={flatIndex === selected}
                  onmouseenter={() => {
                    selected = flatIndex;
                  }}
                  onclick={() => go(hit)}
                >
                  <span class="hit-icon"><Icon name={resultIcon(hit)} size={17} /></span>
                  <span class="hit-copy">
                    <span class="hit-label">{hit.label}</span>
                    <span class="hit-meta">{hit.meta}</span>
                  </span>
                  <span class="hit-badge">{hit.badge}</span>
                  <span class="hit-arrow"><Icon name="arrow-right" size={15} /></span>
                </button>
              {/each}
            </div>
          {/if}
        {/if}
      </div>

      <p class="hint" id="palette-hint">
        <span><kbd>↑</kbd><kbd>↓</kbd> move</span>
        <span><kbd>Enter</kbd> open</span>
        <span><kbd>Esc</kbd> close</span>
        <span class="hint-end">
          {app.demo
            ? "Local demo search. No remote calls."
            : "Searches your library and TMDB."}
        </span>
      </p>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 60;
    display: flex;
    align-items: flex-start;
    justify-content: center;
    padding: clamp(58px, 13vh, 130px) 20px 20px;
    background: rgb(8 5 2 / 0.7);
    backdrop-filter: blur(9px);
    animation: overlay-in 150ms ease-out;
  }

  .palette {
    display: flex;
    flex-direction: column;
    width: min(660px, calc(100vw - 40px));
    max-height: min(620px, calc(100vh - 100px));
    overflow: hidden;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-overlay);
    background: rgb(23 18 9 / 0.94);
    box-shadow: var(--shadow-panel);
    backdrop-filter: blur(24px);
    animation: panel-in 240ms ease-out;
  }

  .search-row {
    display: flex;
    flex: none;
    align-items: center;
    gap: 11px;
    height: 58px;
    padding: 0 16px;
    border-bottom: 1px solid var(--line);
    color: var(--muted);
  }

  input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: none;
    background: transparent;
    color: var(--ink);
    font-family: var(--font-ui);
    font-size: 15px;
  }

  input::placeholder {
    color: var(--muted);
  }

  kbd {
    display: inline-block;
    padding: 1px 6px;
    border: 1px solid var(--line-strong);
    border-radius: 5px;
    background: rgb(247 239 227 / 0.08);
    color: var(--ink-2);
    font-family: var(--font-ui);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.04em;
    line-height: 1.5;
  }

  .results {
    flex: 1;
    overflow-y: auto;
    padding: 6px;
    scrollbar-width: thin;
    scrollbar-color: #3a2f1e transparent;
  }

  .results::-webkit-scrollbar {
    width: 9px;
  }

  .results::-webkit-scrollbar-thumb {
    background: #3a2f1e;
    border: 2px solid transparent;
    border-radius: 8px;
    background-clip: padding-box;
  }

  .group + .group {
    margin-top: 4px;
    padding-top: 4px;
    border-top: 1px solid var(--line);
  }

  .group-label {
    padding: 8px 12px 5px;
    color: var(--muted);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.13em;
  }

  .hit {
    display: flex;
    align-items: center;
    gap: 11px;
    width: 100%;
    padding: 9px 11px;
    border-radius: 10px;
    color: var(--ink-2);
    text-align: left;
  }

  .hit.selected {
    background: rgb(247 239 227 / 0.075);
    color: var(--ink);
  }

  .hit-icon {
    display: grid;
    flex: none;
    place-items: center;
    width: 34px;
    height: 34px;
    border: 1px solid var(--line);
    border-radius: 9px;
    color: var(--ink-2);
  }

  .hit.selected .hit-icon {
    border-color: var(--line-strong);
    color: var(--ink);
  }

  .hit-copy {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }

  .hit-label {
    overflow: hidden;
    font-size: 15px;
    font-weight: 500;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .hit-meta {
    overflow: hidden;
    color: var(--muted);
    font-size: 13px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .hit-badge {
    flex: none;
    padding: 2px 7px;
    border: 1px solid var(--line);
    border-radius: 5px;
    color: var(--muted);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.06em;
  }

  .hit-arrow {
    flex: none;
    color: var(--ink-2);
    opacity: 0;
    transition: opacity 150ms ease-out;
  }

  .hit.selected .hit-arrow {
    opacity: 1;
  }

  .no-results {
    display: flex;
    gap: 14px;
    align-items: flex-start;
    padding: 26px 20px 30px;
  }

  .no-icon {
    display: grid;
    flex: none;
    place-items: center;
    width: 44px;
    height: 44px;
    border: 1px solid var(--line-strong);
    border-radius: 50%;
    color: var(--ink-2);
  }

  .no-results h3 {
    font-size: 15px;
    font-weight: 600;
  }

  .no-results p {
    margin-top: 3px;
    color: var(--muted);
    font-size: 13px;
  }

  .hint {
    display: flex;
    flex: none;
    align-items: center;
    gap: 14px;
    padding: 10px 16px;
    border-top: 1px solid var(--line);
    color: var(--muted);
    font-size: 11px;
  }

  .hint span {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }

  .hint-end {
    margin-left: auto;
  }

  @keyframes overlay-in {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }

  @keyframes panel-in {
    from {
      opacity: 0;
      transform: translateY(12px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  @media (max-width: 760px) {
    .hint-end {
      display: none;
    }
  }
</style>
