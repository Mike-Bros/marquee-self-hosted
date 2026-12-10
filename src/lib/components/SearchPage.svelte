<script lang="ts">
  import { onMount } from "svelte";
  import {
    catalogSearch,
    describeApiError,
    isOfflineError,
    toCatalogueTitle,
    type CatalogueTitle,
  } from "../api";
  import { titles as demoTitles } from "../data/demo";
  import { router } from "../router.svelte";
  import {
    flattenResults,
    searchLocal,
    titleSearchHit,
    type SearchHit,
  } from "../search";
  import { app } from "../state/app.svelte";
  import AttributionFooter from "./AttributionFooter.svelte";
  import DataNotice from "./DataNotice.svelte";
  import Icon from "./Icon.svelte";
  import PageEmpty from "./PageEmpty.svelte";

  let {
    initialQuery = "",
  }: {
    initialQuery?: string;
  } = $props();

  let query = $state("");
  let inputEl: HTMLInputElement | undefined = $state();
  let remote = $state<CatalogueTitle[]>([]);
  let searchState = $state<"idle" | "loading" | "ready" | "error">("idle");
  let searchError = $state("");
  let searchOffline = $state(false);
  let searchStale = $state(false);
  let localOnly = $state(false);
  let totalResults = $state(0);
  let searchSeq = 0;
  let timer: ReturnType<typeof setTimeout> | null = null;

  $effect(() => {
    query = initialQuery;
  });

  $effect(() => {
    const value = query;
    if (app.demo) {
      searchSeq += 1;
      remote = [];
      searchState = "idle";
      searchError = "";
      searchOffline = false;
      searchStale = false;
      localOnly = false;
      totalResults = 0;
      return;
    }

    const seq = ++searchSeq;
    const trimmed = value.trim();
    if (timer !== null) {
      clearTimeout(timer);
      timer = null;
    }
    searchError = "";
    searchOffline = false;

    if (trimmed.length === 0) {
      remote = [];
      searchState = "idle";
      searchStale = false;
      localOnly = false;
      totalResults = 0;
      return;
    }

    searchState = "loading";
    const timeout = setTimeout(() => {
      timer = null;
      void runSearch(trimmed, seq);
    }, 250);
    timer = timeout;

    return () => {
      clearTimeout(timeout);
      if (timer === timeout) timer = null;
    };
  });

  const results = $derived.by(() => {
    if (app.demo) {
      return searchLocal(query, demoTitles);
    }
    return {
      actions: searchLocal(query, []).actions,
      titles: remote.map(titleSearchHit),
    };
  });
  const total = $derived(flattenResults(results).length);
  const showEmpty = $derived(
    query.trim() !== "" &&
      (app.demo || searchState === "ready") &&
      total === 0,
  );
  const suggestions = ["Dune", "Crime", "Netflix", "1999"];

  onMount(() => {
    inputEl?.focus();
  });

  async function runSearch(value: string, seq: number): Promise<void> {
    try {
      const page = await catalogSearch({ query: value });
      if (seq !== searchSeq) return;
      remote = page.items.map(toCatalogueTitle);
      searchStale = page.stale;
      localOnly = page.localOnly;
      totalResults = page.totalResults;
      searchState = "ready";
    } catch (error) {
      if (seq !== searchSeq) return;
      searchError = describeApiError(error);
      searchOffline = isOfflineError(error);
      searchState = "error";
    }
  }

  function retry(): void {
    const value = query.trim();
    if (value.length === 0) return;
    const seq = ++searchSeq;
    searchState = "loading";
    searchError = "";
    void runSearch(value, seq);
  }

  function applySuggestion(value: string): void {
    query = value;
    inputEl?.focus();
  }

  function resultIcon(hit: SearchHit): "arrow-right" | "film" | "tv" | "sparkles" {
    if (hit.kind === "action") return "arrow-right";
    if (hit.title?.kind === "series") return "tv";
    if (hit.title?.kind === "anime") return "sparkles";
    return "film";
  }
</script>

<div class="page">
  <header class="search-head">
    <p class="eyebrow">Search</p>
    <h1 class="page-title">Find something to watch.</h1>
    <p class="subtitle">
      {app.demo
        ? "Titles and actions from the local demo catalogue. No remote calls, no account needed."
        : "Search your saved titles and TMDB. Results are cached for a short time."}
    </p>
  </header>

  <div class="search-box">
    <Icon name="search" size={19} />
    <label class="sr-only" for="search-page-input">Search titles and actions</label>
    <input
      id="search-page-input"
      bind:this={inputEl}
      bind:value={query}
      type="search"
      placeholder="Search titles, genres or actions"
      autocomplete="off"
      spellcheck="false"
    />
    {#if query}
      <button
        class="clear-query"
        onclick={() => {
          query = "";
          inputEl?.focus();
        }}
        aria-label="Clear search"
      >
        <Icon name="close" size={15} />
      </button>
    {/if}
    <kbd>Ctrl K</kbd>
  </div>

  {#if !app.demo}
    {#if searchState === "loading"}
      <p class="search-status" role="status">
        <span class="status-dot" aria-hidden="true"></span>
        Searching TMDB and your library...
      </p>
    {:else if searchState === "error"}
      <div class="notice-wrap">
        <DataNotice
          title={searchOffline ? "You are offline" : "Search could not finish"}
          body={searchError}
          actionLabel="Try again"
          onAction={retry}
          secondaryLabel="Use demo catalogue"
          onSecondary={() => app.useDemoCatalogue()}
        />
      </div>
    {:else if searchState === "ready" && query.trim() !== ""}
      <div class="search-status">
        {#if searchStale}
          <span class="status-badge">Stale results</span>
        {/if}
        {#if localOnly}
          <span class="status-badge">Local matches only</span>
        {/if}
        <span>{totalResults} results</span>
      </div>
    {/if}
  {/if}

  {#if query.trim() === ""}
    <div class="suggestions">
      <span class="suggest-label">Try</span>
      {#each suggestions as suggestion}
        <button onclick={() => applySuggestion(suggestion)}>{suggestion}</button>
      {/each}
    </div>
  {/if}

  {#if showEmpty}
    <div class="empty-wrap">
      <PageEmpty
        icon="search"
        title="No matches for that search"
        body={app.demo
          ? "Try a title, genre, year or an action like Settings. Search covers the demo catalogue only."
          : "Try a different title, genre, year or an action like Settings. Search covers your library and TMDB."}
        primaryLabel="Clear search"
        onPrimary={() => {
          query = "";
          inputEl?.focus();
        }}
        secondaryLabel="Browse Home"
        onSecondary={() => router.navigate("/home")}
      />
    </div>
  {:else}
    <div class="result-groups">
      {#if results.actions.length > 0}
        <section class="result-group" aria-labelledby="search-actions-title">
          <h2 id="search-actions-title">
            {query.trim() ? "Actions" : "Jump to"}
          </h2>
          {#each results.actions as hit (hit.id)}
            <a class="result-row" href={`#${hit.path}`}>
              <span class="result-icon"><Icon name={resultIcon(hit)} size={18} /></span>
              <span class="result-copy">
                <span class="result-label">{hit.label}</span>
                <span class="result-meta">{hit.meta}</span>
              </span>
              <span class="result-badge">{hit.badge}</span>
              <span class="result-arrow"><Icon name="arrow-right" size={16} /></span>
            </a>
          {/each}
        </section>
      {/if}

      {#if results.titles.length > 0}
        <section class="result-group" aria-labelledby="search-titles-title">
          <h2 id="search-titles-title">
            {query.trim() ? "Titles" : "Start with"}
          </h2>
          {#each results.titles as hit (hit.id)}
            <a class="result-row" href={`#${hit.path}`}>
              <span class="result-icon"><Icon name={resultIcon(hit)} size={18} /></span>
              <span class="result-copy">
                <span class="result-label">{hit.label}</span>
                <span class="result-meta">{hit.meta}</span>
              </span>
              <span class="result-badge">{hit.badge}</span>
              <span class="result-arrow"><Icon name="arrow-right" size={16} /></span>
            </a>
          {/each}
        </section>
      {/if}
    </div>
  {/if}

  <p class="palette-note">
    <Icon name="info" size={15} />
    <span>
      The Ctrl K palette searches your library and TMDB too.
      <button
        onclick={() => {
          app.paletteOpen = true;
        }}
      >Open palette</button>
    </span>
  </p>

  <AttributionFooter flush />
</div>

<style>
  .search-head {
    max-width: 760px;
  }

  .subtitle {
    margin-top: 6px;
    color: var(--ink-2);
    font-size: 15px;
  }

  .search-box {
    display: flex;
    align-items: center;
    gap: 12px;
    max-width: 760px;
    height: 56px;
    margin-top: 24px;
    padding: 0 14px;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-panel);
    background: var(--panel);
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

  .clear-query {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    border-radius: 7px;
    color: var(--muted);
  }

  .clear-query:hover {
    background: rgb(247 239 227 / 0.07);
    color: var(--ink);
  }

  kbd {
    flex: none;
    padding: 2px 7px;
    border: 1px solid var(--line-strong);
    border-radius: 5px;
    background: var(--bg);
    color: var(--ink-2);
    font-family: var(--font-ui);
    font-size: 11px;
    font-weight: 600;
  }

  .search-status {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 10px;
    max-width: 760px;
    margin-top: 12px;
    color: var(--muted);
    font-size: 13px;
  }

  .status-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--ember);
    animation: pulse 1s ease-in-out infinite alternate;
  }

  .status-badge {
    padding: 2px 8px;
    border: 1px solid var(--line-strong);
    border-radius: 20px;
    color: var(--ink-2);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.06em;
  }

  .notice-wrap {
    max-width: 760px;
    margin-top: 16px;
  }

  .suggestions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 7px;
    max-width: 760px;
    margin-top: 12px;
  }

  .suggest-label {
    color: var(--muted);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.1em;
  }

  .suggestions button {
    padding: 4px 10px;
    border: 1px solid var(--line);
    border-radius: 20px;
    color: var(--ink-2);
    font-size: 13px;
  }

  .suggestions button:hover {
    border-color: var(--ink-2);
    color: var(--ink);
  }

  .result-groups {
    display: flex;
    flex-direction: column;
    gap: 22px;
    max-width: 980px;
    margin-top: 30px;
  }

  .result-group h2 {
    margin-bottom: 8px;
    color: var(--muted);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.13em;
  }

  .result-row {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 11px;
    border: 1px solid transparent;
    border-radius: 12px;
    transition:
      border-color 150ms ease-out,
      background-color 150ms ease-out;
  }

  .result-row:hover {
    border-color: var(--line);
    background: rgb(247 239 227 / 0.035);
  }

  .result-icon {
    display: grid;
    flex: none;
    place-items: center;
    width: 38px;
    height: 38px;
    border: 1px solid var(--line);
    border-radius: 10px;
    color: var(--ink-2);
  }

  .result-copy {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }

  .result-label {
    overflow: hidden;
    color: var(--ink);
    font-size: 15px;
    font-weight: 500;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .result-meta {
    overflow: hidden;
    color: var(--muted);
    font-size: 13px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .result-badge {
    flex: none;
    padding: 2px 7px;
    border: 1px solid var(--line);
    border-radius: 5px;
    color: var(--muted);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.06em;
  }

  .result-arrow {
    flex: none;
    color: var(--muted);
    opacity: 0;
    transition: opacity 150ms ease-out;
  }

  .result-row:hover .result-arrow {
    opacity: 1;
  }

  .palette-note {
    display: flex;
    align-items: center;
    gap: 8px;
    max-width: 760px;
    margin-top: 28px;
    color: var(--muted);
    font-size: 13px;
  }

  .palette-note button {
    color: var(--ink-2);
    font-weight: 600;
    text-decoration: underline;
    text-underline-offset: 2px;
  }

  .palette-note button:hover {
    color: var(--ink);
  }

  .empty-wrap {
    max-width: 760px;
    margin-top: 24px;
  }

  @keyframes pulse {
    from {
      opacity: 0.45;
    }
    to {
      opacity: 1;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .status-dot {
      animation: none;
    }
  }

  @media (max-width: 1180px) {
    .page-title {
      font-size: 48px;
    }
  }
</style>
