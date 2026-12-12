<script lang="ts">
  import { onMount } from "svelte";
  import {
    catalogBrowse,
    describeApiError,
    isOfflineError,
    toCatalogueTitle,
    type CatalogueTitle,
  } from "../api";
  import { catalogue } from "../data/catalogue.svelte";
  import { providerById, titleById } from "../data/demo";
  import { positionPercent } from "../format";
  import { hasBackend } from "../ipc";
  import { jellyfinItemHref, mediaItemToTitle } from "../jellyfin";
  import { PLAYBACK_FILM_ID } from "../player/sources";
  import { router } from "../router.svelte";
  import { app } from "../state/app.svelte";
  import { home } from "../state/home.svelte";
  import { jellyfinHome } from "../state/jellyfin.svelte";
  import type { ProviderId, Title } from "../types";
  import AttributionFooter from "./AttributionFooter.svelte";
  import DataNotice from "./DataNotice.svelte";
  import FirstRun from "./FirstRun.svelte";
  import Hero from "./Hero.svelte";
  import InlineEmpty from "./InlineEmpty.svelte";
  import PosterCard from "./PosterCard.svelte";
  import PublicDomainCard from "./PublicDomainCard.svelte";
  import Rail from "./Rail.svelte";
  import ResumeCard from "./ResumeCard.svelte";
  import ServiceStrip from "./ServiceStrip.svelte";
  import SkeletonRail from "./SkeletonRail.svelte";
  import TopTenCard from "./TopTenCard.svelte";
  import UpNextCard from "./UpNextCard.svelte";

  onMount(() => {
    void home.load();
    void jellyfinHome.load();
  });

  let catalogueEpoch = app.catalogueEpoch;
  $effect(() => {
    const epoch = app.catalogueEpoch;
    if (epoch !== catalogueEpoch) {
      catalogueEpoch = epoch;
      void home.load();
      void jellyfinHome.load();
    }
  });

  let jellyfinEpoch = app.jellyfinEpoch;
  $effect(() => {
    const epoch = app.jellyfinEpoch;
    if (epoch !== jellyfinEpoch) {
      jellyfinEpoch = epoch;
      void jellyfinHome.load();
    }
  });

  const sourceName = $derived(
    app.activeSource === "all" ? undefined : providerById(app.activeSource).name,
  );
  // The media sample exists only without a backend. A real Jellyfin server
  // is not preview data even when the catalogue is in demo mode.
  const backend = hasBackend();

  // A streaming service gets its own shelves from TMDB discovery, the same
  // server-side path Browse uses. Local sources keep their client-side filter.
  const serviceRequest: ProviderId | null = $derived.by(() => {
    const source = app.activeSource;
    if (source === "all" || source === "jellyfin" || source === "plex") return null;
    if (app.sourceState(source) === "local") return null;
    return source;
  });

  let serviceMovies = $state<CatalogueTitle[]>([]);
  let serviceSeries = $state<CatalogueTitle[]>([]);
  let serviceStatus = $state<"idle" | "loading" | "ready" | "error">("idle");
  let serviceError = $state("");
  let serviceOffline = $state(false);
  let serviceRegion = $state(app.region);
  let serviceSeq = 0;
  let serviceKey = "";

  const serviceFetchKey = $derived(
    `${serviceRequest ?? "none"}|${app.region}|${app.demo}`,
  );

  $effect(() => {
    const key = serviceFetchKey;
    if (key === serviceKey) return;
    serviceKey = key;
    void loadServiceShelves(serviceRequest, app.region);
  });

  async function loadServiceShelves(
    service: ProviderId | null,
    region: string,
  ): Promise<void> {
    const run = ++serviceSeq;
    if (!service) {
      serviceMovies = [];
      serviceSeries = [];
      serviceStatus = "idle";
      serviceError = "";
      serviceOffline = false;
      return;
    }
    serviceStatus = "loading";
    serviceMovies = [];
    serviceSeries = [];
    serviceError = "";
    serviceOffline = false;
    serviceRegion = region;
    try {
      const [movies, series] = await Promise.all([
        catalogBrowse({
          kind: "movie",
          region,
          service,
          sort: "popular",
          page: 1,
          perPage: 20,
        }),
        catalogBrowse({
          kind: "series",
          region,
          service,
          sort: "popular",
          page: 1,
          perPage: 20,
        }),
      ]);
      if (run !== serviceSeq) return;
      serviceMovies = movies.items.map(toCatalogueTitle);
      serviceSeries = series.items.map(toCatalogueTitle);
      serviceRegion = series.region || movies.region || region;
      serviceStatus = "ready";
    } catch (cause) {
      if (run !== serviceSeq) return;
      serviceError = describeApiError(cause);
      serviceOffline = isOfflineError(cause);
      serviceStatus = "error";
    }
  }

  function retryService(): void {
    void loadServiceShelves(serviceRequest, app.region);
  }

  const serviceLoading = $derived(
    serviceStatus === "loading" &&
      serviceMovies.length === 0 &&
      serviceSeries.length === 0,
  );

  const serviceHeroTitle = $derived.by(() => {
    const pool = [...serviceMovies, ...serviceSeries];
    if (pool.length === 0) return undefined;
    return [...pool].sort((left, right) => {
      const artScore =
        Number(Boolean(right.backdropPath)) - Number(Boolean(left.backdropPath));
      return artScore !== 0 ? artScore : right.score - left.score;
    })[0];
  });

  const heroEyebrow = $derived(
    serviceRequest ? `Popular on ${sourceName}` : undefined,
  );

  const ready = $derived(home.status === "ready");
  const hasSections = $derived(catalogue.sections.length > 0);
  const showSkeleton = $derived(!ready && !hasSections);

  const trendingSection = $derived(
    catalogue.sections.find((section) => section.id === "trending-today") ??
      catalogue.sections.find((section) => section.title.toLowerCase().includes("trending")) ??
      catalogue.sections[0],
  );
  const topSection = $derived(
    catalogue.sections.find((section) => section.id === "top-rated-week") ??
      catalogue.sections.find((section) => section.kind === "top10") ??
      catalogue.sections[1],
  );

  const trendingTitles = $derived(
    (trendingSection?.items ?? []).filter((title) =>
      app.matchesSource(title, app.activeSource),
    ),
  );
  const topTitles = $derived(
    (topSection?.items ?? [])
      .filter((title) => app.matchesSource(title, app.activeSource))
      .slice(0, 10),
  );

  const publicDomainTitle = $derived(titleById(PLAYBACK_FILM_ID));

  const heroTitle = $derived.by(() => {
    if (serviceRequest) return serviceHeroTitle;
    if (app.activeSource === "all" && catalogue.demo) {
      return titleById("dune-part-two") ?? trendingTitles[0];
    }
    if (trendingTitles.length === 0) return undefined;
    return [...trendingTitles].sort((left, right) => {
      const artScore =
        Number(Boolean(right.backdropPath)) - Number(Boolean(left.backdropPath));
      return artScore !== 0 ? artScore : right.score - left.score;
    })[0];
  });

  const heroProgress = $derived.by(() => {
    if (!heroTitle) return undefined;
    const local = app.getProgress(heroTitle.id);
    if (local) return local;
    const summary = (heroTitle as CatalogueTitle).progress;
    if (summary && summary.durationSec > 0) {
      return {
        positionMin: Math.round(summary.positionSec / 60),
        totalMin: Math.round(summary.durationSec / 60),
      };
    }
    return undefined;
  });

  const resumeItems = $derived(
    home.resume.filter(
      (entry) =>
        app.activeSource === "all" || entry.providerId === app.activeSource,
    ),
  );

  const upNext = $derived(
    home.upNext.filter(
      (item) =>
        app.activeSource === "all" || item.providerId === app.activeSource,
    ),
  );

  function progressPercentFor(title: Title): number | undefined {
    const progress = app.getProgress(title.id);
    if (
      progress &&
      progress.positionMin > 0 &&
      progress.positionMin < progress.totalMin
    ) {
      return positionPercent(progress.positionMin, progress.totalMin);
    }
    const summary = (title as CatalogueTitle).progress;
    if (
      summary &&
      summary.positionSec > 0 &&
      summary.positionSec < summary.durationSec
    ) {
      return summary.percent;
    }
    if (title.episodeCount && title.episodeCount > 0) {
      const watched = app.watchedCount(title.id);
      if (watched > 0) {
        return positionPercent(watched, title.episodeCount);
      }
    }
    return undefined;
  }

  function clearFilter(): void {
    app.setSourceFilter("all");
  }

  function scrollToTrending(): void {
    const target = document.getElementById("trending-anchor");
    if (!target) return;
    const reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    target.scrollIntoView({
      behavior: reduce ? "auto" : "smooth",
      block: "start",
    });
  }

  function retry(): void {
    void home.load();
  }
</script>

{#if !app.hasSources}
  <FirstRun />
{:else}
  {#if heroTitle}
    <Hero title={heroTitle} progress={heroProgress} eyebrow={heroEyebrow} />
  {/if}

  <ServiceStrip />

  {#if app.demo}
    <div class="status-row">
      <span class="status-badge">Demo catalogue</span>
      <span>Artwork and progress are sample data. Add a TMDB key in Settings for live discovery.</span>
    </div>
  {/if}

  {#if home.continueError && !app.demo}
    <div class="notice-wrap">
      <DataNotice
        title={home.continueOffline ? "Continue list is offline" : "Continue list could not load"}
        body={home.continueError}
        actionLabel="Try again"
        onAction={retry}
        tone="warning"
      />
    </div>
  {/if}

  {#if !serviceRequest}
    {#if catalogue.status === "error"}
      <div class="notice-wrap">
        <DataNotice
          title={catalogue.offline ? "You are offline" : "The catalogue could not refresh"}
          body={`${catalogue.error}${hasSections ? " Showing the last catalogue that loaded." : ""}`}
          actionLabel="Try again"
          onAction={retry}
          secondaryLabel={app.liveData ? "Use demo catalogue" : undefined}
          onSecondary={app.liveData ? () => app.useDemoCatalogue() : undefined}
        />
      </div>
    {:else if catalogue.stale}
      <div class="status-row">
        <span class="status-badge">Stale cache</span>
        <span>Some sections came from the local cache.</span>
        <button class="status-retry" onclick={retry}>Refresh</button>
      </div>
    {/if}
  {/if}

  {#if showSkeleton}
    <p class="sr-only" role="status">Loading the catalogue</p>
  {:else if !ready && hasSections}
    <p class="sr-only" role="status">Refreshing the catalogue</p>
  {/if}

  <Rail title="Continue watching" subtitle="Pick up where you left off" seeAllPath="/history">
    {#if showSkeleton}
      <SkeletonRail variant="wide" count={4} />
    {:else if resumeItems.length === 0}
      <InlineEmpty
        icon="play"
        title="Nothing in progress"
        body={sourceName
          ? `Nothing in progress on ${sourceName}. Clear the filter to see the rest of the catalogue.`
          : "Pick a title and save progress to fill this row."}
        actionLabel={sourceName ? "Clear filter" : "Browse Trending"}
        onAction={sourceName ? clearFilter : scrollToTrending}
      />
    {:else}
      {#each resumeItems as entry (entry.title.id)}
        <ResumeCard
          title={entry.title}
          progress={entry.progress}
          sourceLabel={entry.sourceLabel}
          providerId={entry.providerId}
          season={entry.season}
          episode={entry.episode}
          mediaHref={entry.mediaHref}
        />
      {/each}
    {/if}
  </Rail>

  <Rail title="Up next" subtitle="New episodes from My List" seeAllPath="/my-list">
    {#if showSkeleton}
      <SkeletonRail variant="wide" count={4} />
    {:else if upNext.length === 0}
      <InlineEmpty
        icon="tv"
        title={sourceName ? `No new episodes on ${sourceName}` : "No episodes queued"}
        body={sourceName
          ? "Clear the filter to see the full queue."
          : "Add a series to My List and new episodes will collect here."}
        actionLabel={sourceName ? "Clear filter" : "Open My List"}
        onAction={sourceName ? clearFilter : () => router.navigate("/my-list")}
      />
    {:else}
      {#each upNext as entry (entry.id)}
        <UpNextCard item={entry} sourceLabel={entry.sourceLabel} />
      {/each}
    {/if}
  </Rail>

  {#if app.jellyfinConnected && (app.activeSource === "all" || serviceRequest)}
    <Rail
      title="From Jellyfin"
      subtitle={`${jellyfinHome.server?.name ?? "Your server"}${backend ? "" : " · Preview data"}`}
      seeAllPath="/jellyfin"
    >
      {#if jellyfinHome.status === "loading"}
        <SkeletonRail variant="poster" count={7} />
      {:else if jellyfinHome.status === "error"}
        <InlineEmpty
          icon="server"
          title="Jellyfin could not load"
          body={jellyfinHome.error}
          actionLabel="Try again"
          onAction={() => void jellyfinHome.load()}
        />
      {:else if jellyfinHome.items.length === 0}
        <InlineEmpty
          icon="server"
          title="Your Jellyfin library is empty"
          body="Marquee can reach the server but found no films or series. Add media to a library, then refresh."
          actionLabel="Open Jellyfin"
          onAction={() => router.navigate("/jellyfin")}
        />
      {:else}
        {#each jellyfinHome.items as item (item.id)}
          <PosterCard
            title={mediaItemToTitle(item)}
            href={jellyfinItemHref(item)}
            badge="Jellyfin"
            showList={false}
            progressPercent={item.playedPercent ?? undefined}
          />
        {/each}
      {/if}
    </Rail>
  {/if}

  {#if serviceRequest}
    <Rail
      title={`Popular movies on ${sourceName}`}
      subtitle={`TMDB popular in ${serviceRegion}`}
      seeAllPath="/movies"
    >
      {#if serviceLoading}
        <SkeletonRail variant="poster" count={7} />
      {:else if serviceStatus === "error"}
        <InlineEmpty
          icon="film"
          title={serviceOffline
            ? "You are offline"
            : `Could not load popular movies on ${sourceName}`}
          body={serviceError}
          actionLabel="Try again"
          onAction={retryService}
        />
      {:else if serviceMovies.length === 0}
        <InlineEmpty
          icon="film"
          title={`Nothing to show for ${sourceName} in ${serviceRegion} yet`}
          body={`TMDB has no popular movies for ${sourceName} in this region. Try another service or clear the filter.`}
          actionLabel="Clear filter"
          onAction={clearFilter}
        />
      {:else}
        {#each serviceMovies as title (title.id)}
          <PosterCard title={title} progressPercent={progressPercentFor(title)} />
        {/each}
      {/if}
    </Rail>

    <Rail
      title={`Popular series on ${sourceName}`}
      subtitle={`TMDB popular in ${serviceRegion}`}
      seeAllPath="/shows"
    >
      {#if serviceLoading}
        <SkeletonRail variant="poster" count={7} />
      {:else if serviceStatus === "error"}
        <InlineEmpty
          icon="tv"
          title={serviceOffline
            ? "You are offline"
            : `Could not load popular series on ${sourceName}`}
          body={serviceError}
          actionLabel="Try again"
          onAction={retryService}
        />
      {:else if serviceSeries.length === 0}
        <InlineEmpty
          icon="tv"
          title={`Nothing to show for ${sourceName} in ${serviceRegion} yet`}
          body={`TMDB has no popular series for ${sourceName} in this region. Try another service or clear the filter.`}
          actionLabel="Clear filter"
          onAction={clearFilter}
        />
      {:else}
        {#each serviceSeries as title (title.id)}
          <PosterCard title={title} progressPercent={progressPercentFor(title)} />
        {/each}
      {/if}
    </Rail>
  {:else}
  <div id="trending-anchor">
    <Rail title="Trending" subtitle="TMDB trending today" seeAllPath="/movies">
      {#if showSkeleton}
        <SkeletonRail variant="poster" count={7} />
      {:else if trendingTitles.length === 0}
        <InlineEmpty
          icon="film"
          title={sourceName ? `Nothing trending on ${sourceName}` : "Nothing trending yet"}
          body={sourceName
            ? "The catalogue has no films or series for this source."
            : "The catalogue is empty."}
          actionLabel={sourceName ? "Clear filter" : undefined}
          onAction={sourceName ? clearFilter : undefined}
        />
      {:else}
        {#each trendingTitles as title (title.id)}
          <PosterCard title={title} progressPercent={progressPercentFor(title)} />
        {/each}
      {/if}
    </Rail>
  </div>

  <Rail title="Top 10" subtitle="TMDB top rated this week">
    {#if showSkeleton}
      <SkeletonRail variant="poster" count={5} />
    {:else if topTitles.length === 0}
      <InlineEmpty
        icon="layers"
        title={sourceName ? `No top rated titles on ${sourceName}` : "No titles ranked yet"}
        body={sourceName
          ? "Clear the filter to see the full top ten."
          : "The catalogue is empty."}
        actionLabel={sourceName ? "Clear filter" : undefined}
        onAction={sourceName ? clearFilter : undefined}
      />
    {:else}
      {#each topTitles as title, index (title.id)}
        <TopTenCard rank={index + 1} {title} />
      {/each}
    {/if}
  </Rail>

  {#if publicDomainTitle && app.activeSource === "all"}
    <Rail
      title="Public domain"
      subtitle="Verified free to watch in Marquee · Internet Archive"
    >
      <PublicDomainCard title={publicDomainTitle} />
    </Rail>
  {/if}
  {/if}
{/if}

<AttributionFooter />

<style>
  .notice-wrap {
    padding: 20px 24px 0;
  }

  .status-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 10px;
    margin: 20px 24px 0;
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

  .status-retry:hover {
    color: var(--ink);
  }
</style>
