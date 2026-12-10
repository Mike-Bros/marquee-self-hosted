<script lang="ts">
  import {
    apiErrorCode,
    catalogBrowse,
    catalogSearch,
    describeApiError,
    isOfflineError,
    toCatalogueTitle,
    type BrowsePage as BrowsePayload,
    type CatalogueTitle,
  } from "../api";
  import {
    BROWSE_REGIONS,
    BROWSE_SORTS,
    browseYears,
    genresFor,
    type BrowseSort,
  } from "../browse";
  import { providerById } from "../data/demo";
  import { router } from "../router.svelte";
  import { app } from "../state/app.svelte";
  import JellyfinLibrary from "./JellyfinLibrary.svelte";
  import { browsePool } from "../state/browse.svelte";
  import type { ProviderId } from "../types";
  import AttributionFooter from "./AttributionFooter.svelte";
  import DataNotice from "./DataNotice.svelte";
  import Icon from "./Icon.svelte";
  import PageEmpty from "./PageEmpty.svelte";
  import PosterCard from "./PosterCard.svelte";
  import SkeletonRail from "./SkeletonRail.svelte";

  let {
    scope,
  }: {
    scope: "film" | "series" | "anime";
  } = $props();

  const browseScope = $derived(scope === "film" ? "movie" : scope);

  let items = $state<CatalogueTitle[]>([]);
  let status = $state<"idle" | "loading" | "ready" | "error">("idle");
  let loadingMore = $state(false);
  let error = $state("");
  let offline = $state(false);
  let notImplemented = $state(false);
  let stale = $state(false);
  let demo = $state(true);
  let page = $state(1);
  let totalPages = $state(1);
  let totalResults = $state(0);
  let hasNext = $state(false);
  let source = $state("");
  let region = $state(app.region);
  let genre = $state<number | "all">("all");
  let year = $state<number | "all">("all");
  let sort = $state<BrowseSort>("popular");
  let seq = 0;
  let lastKey = "";
  let searchQuery = $state("");
  let searchItems = $state<CatalogueTitle[]>([]);
  let searchStatus = $state<"idle" | "loading" | "ready" | "error">("idle");
  let searchError = $state("");
  let searchSeq = 0;
  let searchTimer: ReturnType<typeof setTimeout> | null = null;
  const searching = $derived(searchQuery.trim().length >= 2);

  const config = $derived.by(() => {
    switch (scope) {
      case "film":
        return {
          label: "Movies",
          eyebrow: "Browse",
          subtitle: "Films across the services you already use.",
          noun: "film",
          plural: "films",
          icon: "film" as const,
        };
      case "series":
        return {
          label: "Shows",
          eyebrow: "Browse",
          subtitle: "Series, seasons and the next episode.",
          noun: "series",
          plural: "series",
          icon: "tv" as const,
        };
      case "anime":
        return {
          label: "Anime",
          eyebrow: "Browse",
          subtitle: "Animation from Japan, through TMDB. AniList mapping comes later.",
          noun: "anime title",
          plural: "anime titles",
          icon: "sparkles" as const,
        };
    }
  });

  const genreOptions = $derived(genresFor(browseScope));
  const years = $derived(browseYears());
  const plexSource = $derived(app.activeSource === "plex");
  const jellyfinSource = $derived(app.activeSource === "jellyfin");
  const requestService = $derived(
    app.activeSource === "all" || plexSource || jellyfinSource
      ? null
      : app.activeSource,
  );
  const sourceName = $derived(
    app.activeSource === "all" ? undefined : providerById(app.activeSource).name,
  );
  const filterKey = $derived(
    [
      browseScope,
      app.region,
      app.activeSource,
      genre,
      year,
      sort,
    ].join("|"),
  );

  $effect(() => {
    const key = filterKey;
    if (key === lastKey) return;
    lastKey = key;
    void loadFirst();
  });

  $effect(() => {
    const value = searchQuery;
    const activeScope = scope;
    const seq = ++searchSeq;
    if (searchTimer !== null) {
      clearTimeout(searchTimer);
      searchTimer = null;
    }

    const trimmed = value.trim();
    if (trimmed.length < 2) {
      searchItems = [];
      searchStatus = "idle";
      searchError = "";
      return;
    }

    searchStatus = "loading";
    searchError = "";
    searchTimer = setTimeout(() => {
      searchTimer = null;
      void runSearch(trimmed, activeScope, seq);
    }, 250);

    return () => {
      if (searchTimer !== null) {
        clearTimeout(searchTimer);
        searchTimer = null;
      }
    };
  });

  async function loadFirst(): Promise<void> {
    const run = ++seq;
    if (jellyfinSource || plexSource) {
      items = [];
      status = "ready";
      source = jellyfinSource ? "Jellyfin" : "Plex";
      demo = app.demo;
      page = 1;
      totalPages = 1;
      totalResults = 0;
      hasNext = false;
      error = "";
      stale = false;
      offline = false;
      notImplemented = false;
      loadingMore = false;
      return;
    }
    status = "loading";
    error = "";
    offline = false;
    notImplemented = false;
    loadingMore = false;
    try {
      const payload = await catalogBrowse({
        kind: browseScope,
        region: app.region,
        service: requestService,
        genre: genre === "all" ? null : genre,
        year: year === "all" ? null : year,
        sort,
        page: 1,
        perPage: 20,
      });
      if (run !== seq) return;
      apply(payload, false);
    } catch (cause) {
      if (run !== seq) return;
      fail(cause);
    }
  }

  async function loadMore(): Promise<void> {
    if (!hasNext || status === "loading" || loadingMore) return;
    const run = seq;
    loadingMore = true;
    try {
      const payload = await catalogBrowse({
        kind: browseScope,
        region: app.region,
        service: requestService,
        genre: genre === "all" ? null : genre,
        year: year === "all" ? null : year,
        sort,
        page: page + 1,
        perPage: 20,
      });
      if (run !== seq) return;
      apply(payload, true);
    } catch (cause) {
      if (run !== seq) return;
      fail(cause);
    } finally {
      if (run === seq) loadingMore = false;
    }
  }

  async function runSearch(
    value: string,
    activeScope: typeof scope,
    run: number,
  ): Promise<void> {
    try {
      const payload = await catalogSearch({ query: value });
      if (run !== searchSeq) return;
      searchItems = payload.items
        .map(toCatalogueTitle)
        .filter((title) => inScope(title, activeScope))
        .map((title) =>
          activeScope === "anime" ? { ...title, kind: "anime" as const } : title,
        );
      searchStatus = "ready";
      searchError = "";
    } catch (cause) {
      if (run !== searchSeq) return;
      searchError = describeApiError(cause);
      searchStatus = "error";
    }
  }

  function inScope(
    title: CatalogueTitle,
    activeScope: "film" | "series" | "anime",
  ): boolean {
    if (activeScope === "anime") {
      return title.genres.some((genre) => genre.toLowerCase() === "animation");
    }
    return title.kind === activeScope;
  }

  function retrySearch(): void {
    const value = searchQuery.trim();
    if (value.length < 2) return;
    const run = ++searchSeq;
    searchStatus = "loading";
    searchError = "";
    void runSearch(value, scope, run);
  }

  function clearSearch(): void {
    searchQuery = "";
  }

  function apply(payload: BrowsePayload, append: boolean): void {
    const mapped = payload.items.map(toCatalogueTitle);
    const seen = new Set(append ? items.map((item) => item.id) : []);
    const nextItems = append
      ? [...items, ...mapped.filter((item) => !seen.has(item.id))]
      : mapped;
    items = nextItems;
    page = payload.page;
    totalPages = payload.totalPages;
    totalResults = payload.totalResults;
    hasNext = payload.hasNext;
    source = payload.source;
    region = payload.region;
    stale = payload.stale;
    demo = payload.demo;
    error = "";
    offline = false;
    notImplemented = false;
    status = "ready";
    browsePool.remember(mapped);
  }

  function fail(cause: unknown): void {
    error = describeApiError(cause);
    offline = isOfflineError(cause);
    notImplemented = apiErrorCode(cause) === "NOT_IMPLEMENTED";
    status = items.length > 0 ? "ready" : "error";
    loadingMore = false;
  }

  function retry(): void {
    void loadFirst();
  }

  function setService(value: string): void {
    app.setSourceFilter(value === "all" ? "all" : (value as ProviderId));
  }

  function setRegion(value: string): void {
    void app.setRegion(value);
  }

  function resetFilters(): void {
    searchQuery = "";
    genre = "all";
    year = "all";
    sort = "popular";
    if (app.activeSource !== "all") {
      app.setSourceFilter("all");
    }
  }

  function resetAll(): void {
    resetFilters();
    if (app.region !== "US") {
      void app.setRegion("US");
    }
  }
</script>

<div class="page">
  <header class="browse-head">
    <p class="eyebrow">{config.eyebrow}</p>
    <h1 class="page-title">{config.label}</h1>
    <p class="subtitle">{config.subtitle}</p>
    <div class="head-meta">
      {#if (status === "ready" || items.length > 0) && !jellyfinSource}
        <span class="num">
          {totalResults} {totalResults === 1 ? config.noun : config.plural}
        </span>
      {/if}
      {#if source}
        <span class="dot" aria-hidden="true">·</span>
        <span>Source: <b>{source}</b></span>
      {/if}
      {#if !jellyfinSource && !plexSource}
        <span class="dot" aria-hidden="true">·</span>
        <span>Region: <b>{region}</b></span>
      {/if}
    </div>
  </header>

  {#if !jellyfinSource && !plexSource}
    <div class="shelf-search">
      <Icon name="search" size={18} />
      <label class="sr-only" for="browse-search">
        Search {config.plural} by title
      </label>
      <input
        id="browse-search"
        bind:value={searchQuery}
        type="search"
        placeholder={`Search ${config.plural} by title`}
        autocomplete="off"
        spellcheck="false"
      />
      {#if searchQuery}
        <button class="search-clear" onclick={clearSearch} aria-label="Clear search">
          <Icon name="close" size={15} />
        </button>
      {/if}
    </div>
  {/if}

  <section class="filters" aria-label={`${config.label} filters`}>
    <label class="field">
      <span>Service</span>
      <select
        value={app.activeSource}
        onchange={(event) => setService(event.currentTarget.value)}
      >
        <option value="all">All services</option>
        <option value="jellyfin">Jellyfin</option>
        <option value="plex">Plex</option>
        {#each app.subscribed as id}
          <option value={id}>{providerById(id).name}</option>
        {/each}
        {#if app.activeSource !== "all" && app.activeSource !== "jellyfin" && app.activeSource !== "plex" && !app.subscribed.includes(app.activeSource)}
          <option value={app.activeSource}>{providerById(app.activeSource).name}</option>
        {/if}
      </select>
    </label>

    {#if !jellyfinSource && !plexSource}
      <label class="field">
        <span>Genre</span>
        <select
          value={genre}
          onchange={(event) => {
            const value = event.currentTarget.value;
            genre = value === "all" ? "all" : Number(value);
          }}
        >
          <option value="all">Any genre</option>
          {#each genreOptions as option}
            <option value={option.id}>{option.label}</option>
          {/each}
        </select>
      </label>

      <label class="field">
        <span>Year</span>
        <select
          value={year}
          onchange={(event) => {
            const value = event.currentTarget.value;
            year = value === "all" ? "all" : Number(value);
          }}
        >
          <option value="all">Any year</option>
          {#each years as option}
            <option value={option}>{option}</option>
          {/each}
        </select>
      </label>

      <label class="field">
        <span>Sort</span>
        <select
          value={sort}
          onchange={(event) => {
            sort = event.currentTarget.value as BrowseSort;
          }}
        >
          {#each BROWSE_SORTS as option}
            <option value={option.id}>{option.label}</option>
          {/each}
        </select>
      </label>

      <label class="field region">
        <span>Region</span>
        <select value={app.region} onchange={(event) => setRegion(event.currentTarget.value)}>
          {#each BROWSE_REGIONS as option}
            <option value={option.id}>{option.label}</option>
          {/each}
        </select>
      </label>
    {/if}

    <button class="reset" onclick={resetFilters}>
      <Icon name="refresh" size={14} />
      <span>Reset filters</span>
    </button>
  </section>

  {#if jellyfinSource}
    <div class="jellyfin-wrap">
      <JellyfinLibrary />
    </div>
  {:else if plexSource}
    <PageEmpty
      icon="server"
      title="Plex lives on its own shelf"
      body={app.plexConnected
        ? "Browse your Plex movie and show libraries, posters and episodes there. Play a browser-compatible file in the Marquee player."
        : "Connect a Plex server in Settings to browse its libraries."}
      primaryLabel={app.plexConnected ? "Open Plex" : "Open Settings"}
      onPrimary={() => router.navigate(app.plexConnected ? "/plex" : "/settings")}
      secondaryLabel={app.plexConnected ? "Manage server" : "Clear filter"}
      onSecondary={() => router.navigate(app.plexConnected ? "/settings" : "/home")}
    />
  {:else}
  {#if demo}
    <div class="notice-wrap">
      <DataNotice
        title="Demo catalogue"
        body="Filters run over the sample titles. Add a TMDB key in Settings for live discovery and real service filters."
        tone="info"
      />
    </div>
  {/if}

  {#if stale}
    <div class="status-row">
      <span class="status-badge">Stale cache</span>
      <span>These results came from the local TMDB cache.</span>
      <button class="status-retry" onclick={retry}>Refresh</button>
    </div>
  {/if}

  {#if error && items.length > 0}
    <div class="notice-wrap">
      <DataNotice
        title={offline ? "You are offline" : "More results could not load"}
        body={`${error} Showing the results already loaded.`}
        actionLabel="Try again"
        onAction={retry}
        tone="warning"
      />
    </div>
  {/if}

  {#if searching}
    {#if searchStatus === "loading" || searchStatus === "idle"}
      <p class="search-status" role="status">
        <span class="status-dot" aria-hidden="true"></span>
        Searching TMDB and your library...
      </p>
    {:else if searchStatus === "error"}
      <DataNotice
        title="Search could not finish"
        body={searchError}
        actionLabel="Try again"
        onAction={retrySearch}
      />
    {:else if searchItems.length === 0}
      <PageEmpty
        icon={config.icon}
        title={`No ${config.plural} match that search`}
        body="Search covers your library and TMDB, not only this shelf. Try another title."
        primaryLabel="Clear search"
        onPrimary={clearSearch}
      />
    {:else}
      <p class="search-status" role="status">
        {searchItems.length}
        {searchItems.length === 1 ? config.noun : config.plural} for
        "{searchQuery.trim()}"
      </p>
      <div class="shelf" aria-live="polite">
        {#each searchItems as title (title.id)}
          <PosterCard {title} />
        {/each}
      </div>
    {/if}
  {:else if status === "loading" && items.length === 0}
    <p class="sr-only" role="status">Loading {config.plural}</p>
    <div class="skeleton-wrap"><SkeletonRail variant="poster" count={10} /></div>
  {:else if status === "error" && items.length === 0}
    <DataNotice
      title={offline
        ? "You are offline"
        : notImplemented
          ? "Not implemented on the server"
          : "The catalogue could not load"}
      body={notImplemented
        ? `${error} This is not a connection problem, and no demo catalogue was substituted for this request.`
        : `${error} Check your connection or change the region and filters.`}
      actionLabel="Try again"
      onAction={retry}
      secondaryLabel={app.liveData && !notImplemented ? "Use demo catalogue" : undefined}
      onSecondary={app.liveData && !notImplemented
        ? () => app.useDemoCatalogue()
        : undefined}
    />
  {:else if items.length === 0}
    <PageEmpty
      icon={config.icon}
      title={
        sourceName
          ? `No ${config.noun} on ${sourceName}`
          : `No ${config.noun} with these filters`
      }
      body={
        sourceName
          ? "TMDB has nothing for this service and filter set in this region. Clear the filters to widen the search."
          : "Try another genre, year or sort. The region matters too: availability differs by country."
      }
      primaryLabel="Reset filters"
      onPrimary={resetFilters}
      secondaryLabel="Reset region too"
      onSecondary={resetAll}
    />
  {:else}
    <div class="shelf" aria-live="polite">
      {#each items as title (title.id)}
        <PosterCard {title} />
      {/each}
    </div>

    <div class="pager">
      <span class="num">Page {page} of {totalPages}</span>
      {#if hasNext}
        <button class="button-line" onclick={() => void loadMore()} disabled={loadingMore}>
          {loadingMore ? "Loading..." : "Load more"}
          <Icon name="chevron-right" size={15} />
        </button>
      {:else}
        <span class="end">End of the shelf.</span>
      {/if}
    </div>
  {/if}
  {/if}

  <AttributionFooter flush />
</div>

<style>
  .browse-head {
    margin-bottom: 20px;
  }

  .subtitle {
    margin-top: 6px;
    color: var(--ink-2);
    font-size: 15px;
  }

  .head-meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin-top: 12px;
    color: var(--muted);
    font-size: 13px;
  }

  .head-meta b {
    color: var(--ink-2);
    font-weight: 600;
  }

  .dot {
    color: var(--muted);
  }

  .shelf-search {
    display: flex;
    align-items: center;
    gap: 10px;
    max-width: 520px;
    height: 44px;
    margin-top: 18px;
    padding: 0 12px;
    border: 1px solid var(--line-strong);
    border-radius: 12px;
    background: var(--panel);
    color: var(--muted);
  }

  .shelf-search input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: none;
    background: transparent;
    color: var(--ink);
    font-family: var(--font-ui);
    font-size: 14px;
  }

  .shelf-search input::placeholder {
    color: var(--muted);
  }

  .search-clear {
    display: grid;
    flex: none;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 6px;
    color: var(--muted);
  }

  .search-clear:hover {
    background: rgb(247 239 227 / 0.07);
    color: var(--ink);
  }

  .search-status {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin-top: 18px;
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

  .filters {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 12px;
    padding: 14px;
    border: 1px solid var(--line);
    border-radius: var(--radius-panel);
    background: var(--panel);
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 5px;
    min-width: 132px;
  }

  .field.region {
    min-width: 150px;
  }

  .field span {
    color: var(--muted);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.1em;
    text-transform: uppercase;
  }

  select {
    height: 36px;
    padding: 0 30px 0 10px;
    border: 1px solid var(--line-strong);
    border-radius: 9px;
    background: var(--raised);
    color: var(--ink);
    font-size: 13px;
    cursor: pointer;
  }

  select:hover,
  select:focus-visible {
    border-color: var(--ink-2);
  }

  .reset {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    height: 36px;
    margin-left: auto;
    padding: 0 12px;
    border: 1px solid var(--line-strong);
    border-radius: 9px;
    color: var(--ink-2);
    font-size: 13px;
    font-weight: 600;
  }

  .reset:hover {
    border-color: var(--ink-2);
    color: var(--ink);
  }

  .status-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 10px;
    margin-top: 16px;
    color: var(--muted);
    font-size: 13px;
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

  .status-retry {
    color: var(--ink-2);
    font-size: 13px;
    font-weight: 600;
    text-decoration: underline;
    text-underline-offset: 2px;
  }

  .notice-wrap {
    margin-top: 16px;
  }

  .jellyfin-wrap {
    margin-top: 20px;
  }

  .shelf {
    display: flex;
    flex-wrap: wrap;
    gap: 26px 16px;
    align-items: flex-start;
    margin-top: 24px;
  }

  .skeleton-wrap {
    margin-top: 24px;
  }

  .pager {
    display: flex;
    align-items: center;
    gap: 16px;
    margin-top: 28px;
    color: var(--muted);
    font-size: 13px;
  }

  .pager .button-line {
    margin-left: auto;
  }

  .end {
    margin-left: auto;
    color: var(--muted);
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
