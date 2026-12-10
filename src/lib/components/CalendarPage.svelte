<script lang="ts">
  import type { CatalogueCalendarEntry } from "../api";
  import { providerById } from "../data/demo";
  import { posterUrl, thumbUrl } from "../data/tmdb";
  import {
    countdownLabel,
    dateFromIso,
    dayDifference,
    formatAirDate,
    formatAirDateLong,
    formatEpisodeCode,
    localDateKey,
  } from "../format";
  import { providerDisplayName, resolveProviderTarget } from "../offers";
  import { router } from "../router.svelte";
  import { app } from "../state/app.svelte";
  import { calendar } from "../state/calendar.svelte";
  import { openOfferTarget } from "../state/offer-actions";
  import type { ProviderId } from "../types";
  import Artwork from "./Artwork.svelte";
  import AttributionFooter from "./AttributionFooter.svelte";
  import DataNotice from "./DataNotice.svelte";
  import Icon from "./Icon.svelte";
  import PageEmpty from "./PageEmpty.svelte";
  import ProviderMark from "./ProviderMark.svelte";

  let selectedDay = $state<string | null>(null);
  let lastEpoch = app.catalogueEpoch;

  $effect(() => {
    const epoch = app.catalogueEpoch;
    if (epoch !== lastEpoch) {
      lastEpoch = epoch;
      void calendar.load(true);
    } else if (calendar.status === "idle") {
      void calendar.load();
    }
  });

  function providerFor(entry: CatalogueCalendarEntry): ProviderId | undefined {
    return (
      entry.title.availability.find((item) => item.type === "stream")?.providerId ??
      entry.title.providers[0]
    );
  }

  function matchesActive(entry: CatalogueCalendarEntry): boolean {
    if (app.activeSource === "jellyfin" || app.activeSource === "plex") return true;
    return app.matchesSource(entry.title, app.activeSource);
  }

  const windowEntries = $derived(
    calendar.entries.filter((entry) => !entry.beyondWindow && matchesActive(entry)),
  );
  const beyondEntries = $derived(
    calendar.entries.filter((entry) => entry.beyondWindow && matchesActive(entry)),
  );

  function addDays(key: string, offset: number): string {
    const date = dateFromIso(key);
    if (!date) return key;
    date.setDate(date.getDate() + offset);
    return localDateKey(date);
  }

  function chipLabel(key: string): string {
    const difference = dayDifference(key);
    if (difference === 0) return "Today";
    if (difference === 1) return "Tomorrow";
    const date = dateFromIso(key);
    if (!date) return key;
    return new Intl.DateTimeFormat("en-US", { weekday: "short" }).format(date);
  }

  const chips = $derived.by(() => {
    const start = calendar.fromDate || localDateKey();
    return Array.from({ length: 7 }, (_, index) => {
      const key = addDays(start, index);
      const entries = windowEntries.filter((entry) => entry.airDate === key);
      return {
        key,
        label: chipLabel(key),
        date: formatAirDate(key),
        count: entries.length,
      };
    });
  });

  $effect(() => {
    const available = chips;
    if (available.length === 0) {
      selectedDay = null;
      return;
    }
    if (!selectedDay || !available.some((chip) => chip.key === selectedDay)) {
      selectedDay =
        available.find((chip) => chip.count > 0)?.key ?? available[0]?.key ?? null;
    }
  });

  const selectedEntries = $derived(
    selectedDay
      ? windowEntries.filter((entry) => entry.airDate === selectedDay)
      : windowEntries,
  );
  const selectedLabel = $derived(
    selectedDay ? formatAirDateLong(selectedDay) : "This week",
  );

  const upcoming = $derived(
    windowEntries.filter(
      (entry) => entry.kind === "next" && (dayDifference(entry.airDate) ?? 0) >= 0,
    ),
  );
  const nextUp = $derived(
    upcoming[0] ??
      windowEntries.find((entry) => entry.kind === "next") ??
      windowEntries[0],
  );
  const nextProvider = $derived(nextUp ? providerFor(nextUp) : undefined);
  const nextTarget = $derived(
    nextUp && nextProvider
      ? resolveProviderTarget(nextProvider, nextUp.title, app.region)
      : null,
  );

  const failed = $derived(calendar.status === "error");
  const loading = $derived(
    calendar.status === "idle" || (calendar.status === "loading" && calendar.entries.length === 0),
  );
  const offline = $derived(calendar.offline);
  const sourceName = $derived(
    app.activeSource === "all" ? undefined : providerById(app.activeSource).name,
  );

  function retry(): void {
    void calendar.load(true);
  }

  function openEntry(entry: CatalogueCalendarEntry): void {
    router.navigate(`/detail/${encodeURIComponent(entry.title.id)}`);
  }
</script>

<div class="page">
  <header class="calendar-head">
    <div>
      <p class="eyebrow">Library</p>
      <h1 class="page-title">Calendar</h1>
      <p class="subtitle">
        Next episodes from My List, grouped by your local day. TMDB gives air dates
        without a broadcast time, so Marquee does not invent a clock time.
      </p>
    </div>
    <div class="head-meta">
      <span>Region <b>{app.region}</b></span>
      <span class="dot" aria-hidden="true">·</span>
      <span>Source <b>{calendar.source || "TMDB"}</b></span>
      {#if sourceName}
        <span class="dot" aria-hidden="true">·</span>
        <span>Filtered by <b>{sourceName}</b></span>
      {/if}
    </div>
  </header>

  {#if calendar.demo}
    <div class="notice-wrap">
      <DataNotice
        title="Demo calendar"
        body="These air dates are sample data relative to today. Add a TMDB key in Settings for live air dates from your library."
        tone="info"
      />
    </div>
  {/if}

  {#if calendar.stale}
    <div class="status-row">
      <span class="status-badge">Stale cache</span>
      <span>Air dates came from the local TMDB cache.</span>
      <button class="status-retry" onclick={retry}>Refresh</button>
    </div>
  {/if}

  {#if failed}
    <DataNotice
      title={offline ? "You are offline" : "The calendar could not load"}
      body={`${calendar.error} Calendar needs TMDB air dates for your library.`}
      actionLabel="Try again"
      onAction={retry}
      secondaryLabel={app.liveData ? "Use demo catalogue" : undefined}
      onSecondary={app.liveData ? () => app.useDemoCatalogue() : undefined}
    />
  {:else if loading}
    <p class="sr-only" role="status">Loading the calendar</p>
    <div class="calendar-skeleton" aria-hidden="true">
      <span class="hero"></span>
      <div class="chips">
        {#each Array.from({ length: 7 }) as _}<span></span>{/each}
      </div>
      {#each Array.from({ length: 3 }) as _}<span class="row"></span>{/each}
    </div>
  {:else if calendar.entries.length === 0}
    <PageEmpty
      icon="calendar"
      title="Nothing scheduled this week"
      body="Add a series to My List and its next episode will show up here. Marquee uses TMDB air dates, so it never guesses a date."
      primaryLabel="Open My List"
      onPrimary={() => router.navigate("/my-list")}
      secondaryLabel="Browse Shows"
      onSecondary={() => router.navigate("/shows")}
    />
  {:else if windowEntries.length === 0 && beyondEntries.length === 0}
    <PageEmpty
      icon="calendar"
      title={sourceName ? `No episodes on ${sourceName}` : "No episodes in this window"}
      body="Clear the source filter to see the rest of the calendar."
      primaryLabel="Clear filter"
      onPrimary={() => app.setSourceFilter("all")}
      secondaryLabel="Open Settings"
      onSecondary={() => router.navigate("/settings")}
    />
  {:else}
    {#if nextUp}
      <section class="next-card" aria-labelledby="calendar-next-title">
        <div class="next-art">
          <Artwork
            src={
              nextUp.stillPath
                ? thumbUrl(nextUp.stillPath)
                : nextUp.title.backdropPath
                  ? thumbUrl(nextUp.title.backdropPath)
                  : ""
            }
            alt=""
            title={nextUp.title.title}
            accent={nextUp.title.accent}
            objectPosition="center 38%"
          />
          <span class="next-wash" aria-hidden="true"></span>
          <span class="ep-badge num">
            {formatEpisodeCode(nextUp.season, nextUp.episode)}
          </span>
          <span class="when-badge num">{countdownLabel(nextUp.airDate)}</span>
        </div>
        <div class="next-copy">
          <p class="next-label">Next up</p>
          <h2 id="calendar-next-title">{nextUp.title.title}</h2>
          <p class="next-episode">
            {#if nextUp.name}{nextUp.name} · {/if}
            <span class="num">{formatAirDate(nextUp.airDate)}</span>
          </p>
          <p class="next-meta">
            {#if nextProvider}{providerDisplayName(providerById(nextProvider))} · {/if}
            Season {nextUp.season}, episode {nextUp.episode}
            {#if nextUp.title.episodeCount}of {nextUp.title.episodeCount}{/if}
          </p>
          <div class="next-actions">
            <button class="button-paper" onclick={() => openEntry(nextUp)}>
              View title
              <Icon name="arrow-right" size={15} />
            </button>
            {#if nextTarget}
              <button
                class="button-line"
                onclick={() => void openOfferTarget(nextTarget, nextUp.title.id)}
              >
                <Icon name="external" size={14} />
                {nextTarget.label}
              </button>
            {/if}
          </div>
        </div>
      </section>
    {/if}

    <section class="week" aria-labelledby="calendar-week-title">
      <div class="section-line">
        <h2 class="section-head" id="calendar-week-title">This week</h2>
        <span class="section-note num">
          {calendar.fromDate} to {calendar.toDate}
        </span>
      </div>

      <div class="day-chips" role="list" aria-label="Choose a day">
        {#each chips as chip (chip.key)}
          <button
            class="day-chip"
            class:active={selectedDay === chip.key}
            aria-pressed={selectedDay === chip.key}
            onclick={() => {
              selectedDay = chip.key;
            }}
          >
            <span class="day-name">{chip.label}</span>
            <span class="day-date num">{chip.date}</span>
            <span class="dots" aria-hidden="true">
              {#each Array(Math.min(chip.count, 3)) as _}<i></i>{/each}
            </span>
            <span class="sr-only">
              {chip.count} {chip.count === 1 ? "episode" : "episodes"}
            </span>
            {#if chip.count > 3}
              <span class="more num">+{chip.count - 3}</span>
            {/if}
          </button>
        {/each}
      </div>

      <div class="day-head">
        <h3>{selectedLabel}</h3>
        <span class="num">{selectedEntries.length} {selectedEntries.length === 1 ? "episode" : "episodes"}</span>
      </div>

      {#if selectedEntries.length === 0}
        <div class="day-empty">
          <Icon name="calendar" size={22} />
          <p>No air dates on this day. Pick another chip or see the rest of the week.</p>
        </div>
      {:else}
        <div class="episode-list">
          {#each selectedEntries as entry (entry.id)}
            {@const provider = providerFor(entry)}
            <article class="episode-row">
              <button class="row-hit" onclick={() => openEntry(entry)}>
                <span class="poster">
                  <Artwork
                    src={
                      entry.stillPath
                        ? thumbUrl(entry.stillPath)
                        : entry.title.posterPath
                          ? posterUrl(entry.title.posterPath)
                          : ""
                    }
                    alt=""
                    title={entry.title.title}
                    accent={entry.title.accent}
                    objectPosition="center 32%"
                  />
                </span>
                <span class="row-copy">
                  <span class="row-title">{entry.title.title}</span>
                  <span class="row-line">
                    <span class="mini-badge num">{formatEpisodeCode(entry.season, entry.episode)}</span>
                    {#if entry.kind === "last"}
                      <span class="kind-badge">Aired</span>
                    {:else}
                      <span class="kind-badge next">Airs next</span>
                    {/if}
                    {#if entry.name}<span class="ep-name">{entry.name}</span>{/if}
                  </span>
                  <span class="row-meta">
                    <span class="num">{formatAirDate(entry.airDate)}</span>
                    <span class="dot" aria-hidden="true">·</span>
                    <span class="num">{countdownLabel(entry.airDate)}</span>
                    {#if provider}
                      <span class="dot" aria-hidden="true">·</span>
                      <span class="provider">
                        <ProviderMark provider={providerById(provider)} height={12} showLocalName={false} />
                        {providerById(provider).name}
                      </span>
                    {/if}
                  </span>
                </span>
                <span class="row-arrow"><Icon name="arrow-right" size={16} /></span>
              </button>
            </article>
          {/each}
        </div>
      {/if}
    </section>

    {#if beyondEntries.length > 0}
      <section class="week beyond" aria-labelledby="calendar-beyond-title">
        <div class="section-line">
          <h2 class="section-head" id="calendar-beyond-title">Beyond this week</h2>
          <span class="section-note">Already on the radar</span>
        </div>
        <div class="episode-list">
          {#each beyondEntries as entry (entry.id)}
            {@const provider = providerFor(entry)}
            <article class="episode-row">
              <button class="row-hit" onclick={() => openEntry(entry)}>
                <span class="poster">
                  <Artwork
                    src={
                      entry.stillPath
                        ? thumbUrl(entry.stillPath)
                        : entry.title.posterPath
                          ? posterUrl(entry.title.posterPath)
                          : ""
                    }
                    alt=""
                    title={entry.title.title}
                    accent={entry.title.accent}
                    objectPosition="center 32%"
                  />
                </span>
                <span class="row-copy">
                  <span class="row-title">{entry.title.title}</span>
                  <span class="row-line">
                    <span class="mini-badge num">{formatEpisodeCode(entry.season, entry.episode)}</span>
                    {#if entry.name}<span class="ep-name">{entry.name}</span>{/if}
                  </span>
                  <span class="row-meta">
                    <span class="num">{formatAirDate(entry.airDate)}</span>
                    <span class="dot" aria-hidden="true">·</span>
                    <span class="num">{countdownLabel(entry.airDate)}</span>
                    {#if provider}
                      <span class="dot" aria-hidden="true">·</span>
                      <span class="provider">
                        <ProviderMark provider={providerById(provider)} height={12} showLocalName={false} />
                        {providerById(provider).name}
                      </span>
                    {/if}
                  </span>
                </span>
                <span class="row-arrow"><Icon name="arrow-right" size={16} /></span>
              </button>
            </article>
          {/each}
        </div>
      </section>
    {/if}
  {/if}

  <AttributionFooter flush />
</div>

<style>
  .calendar-head {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 24px;
    margin-bottom: 22px;
  }

  .subtitle {
    max-width: 640px;
    margin-top: 6px;
    color: var(--ink-2);
    font-size: 15px;
    line-height: 1.55;
  }

  .head-meta {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 8px;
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

  .notice-wrap {
    margin-bottom: 16px;
  }

  .status-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 10px;
    margin-bottom: 16px;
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

  .next-card {
    display: grid;
    grid-template-columns: minmax(0, 1.35fr) minmax(300px, 0.85fr);
    overflow: hidden;
    border: 1px solid var(--line);
    border-radius: var(--radius-panel);
    background: var(--panel);
  }

  .next-art {
    position: relative;
    min-height: 300px;
    --art-scale: 1;
    --fallback-size: 28px;
  }

  .next-art :global(img) {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .next-wash {
    position: absolute;
    inset: 0;
    background:
      linear-gradient(90deg, transparent 40%, rgb(23 18 9 / 0.86) 100%),
      linear-gradient(0deg, rgb(12 9 6 / 0.62), transparent 55%);
    pointer-events: none;
  }

  .ep-badge,
  .when-badge {
    position: absolute;
    z-index: 1;
    padding: 4px 10px;
    border-radius: 7px;
    background: rgb(8 5 2 / 0.78);
    color: var(--ink);
    font-size: 12px;
    font-weight: 700;
    letter-spacing: 0.06em;
  }

  .ep-badge {
    top: 14px;
    left: 14px;
  }

  .when-badge {
    right: 14px;
    bottom: 14px;
    background: var(--ink);
    color: var(--bg);
  }

  .next-copy {
    display: flex;
    flex-direction: column;
    justify-content: center;
    padding: 28px;
  }

  .next-label {
    color: var(--ember);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.16em;
    text-transform: uppercase;
  }

  .next-copy h2 {
    margin-top: 8px;
    font-family: var(--font-display);
    font-size: 36px;
    font-weight: 600;
    line-height: 1.08;
  }

  .next-episode {
    margin-top: 8px;
    color: var(--ink-2);
    font-size: 15px;
  }

  .next-meta {
    margin-top: 4px;
    color: var(--muted);
    font-size: 13px;
  }

  .next-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 20px;
  }

  .week {
    margin-top: 34px;
  }

  .week.beyond {
    margin-top: 38px;
    padding-top: 24px;
    border-top: 1px solid var(--line);
  }

  .section-line {
    display: flex;
    align-items: baseline;
    gap: 12px;
  }

  .section-note {
    color: var(--muted);
    font-size: 13px;
  }

  .day-chips {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: 8px;
    margin-top: 14px;
  }

  .day-chip {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 3px;
    padding: 11px 12px;
    border: 1px solid var(--line);
    border-radius: 12px;
    background: var(--panel);
    color: var(--ink-2);
    text-align: left;
    transition:
      border-color 150ms ease-out,
      background-color 150ms ease-out,
      transform 150ms ease-out;
  }

  .day-chip:hover {
    border-color: var(--line-strong);
    transform: translateY(-1px);
  }

  .day-chip.active {
    border-color: var(--ember);
    background: rgb(245 165 36 / 0.08);
    color: var(--ink);
  }

  .day-name {
    font-size: 13px;
    font-weight: 600;
  }

  .day-date {
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.02em;
  }

  .day-chip.active .day-date {
    color: var(--ink-2);
  }

  .dots {
    display: flex;
    gap: 3px;
    height: 5px;
    margin-top: 4px;
  }

  .dots i {
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--ember);
  }

  .more {
    position: absolute;
    right: 9px;
    bottom: 8px;
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
  }

  .day-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
    margin-top: 24px;
  }

  .day-head h3 {
    font-size: 15px;
    font-weight: 600;
  }

  .day-head span {
    color: var(--muted);
    font-size: 13px;
  }

  .day-empty {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 12px;
    padding: 20px;
    border: 1px dashed var(--line-strong);
    border-radius: var(--radius-panel);
    color: var(--muted);
    font-size: 13px;
  }

  .day-empty :global(svg) {
    flex: none;
    color: var(--ink-2);
  }

  .episode-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-top: 12px;
  }

  .episode-row {
    border: 1px solid var(--line);
    border-radius: 12px;
    background: var(--panel);
    transition:
      border-color 150ms ease-out,
      background-color 150ms ease-out;
  }

  .episode-row:hover {
    border-color: var(--line-strong);
    background: var(--raised);
  }

  .row-hit {
    display: flex;
    align-items: center;
    gap: 14px;
    width: 100%;
    padding: 10px 14px;
    color: inherit;
    text-align: left;
  }

  .poster {
    flex: none;
    width: 58px;
    aspect-ratio: 2 / 3;
    overflow: hidden;
    border-radius: 8px;
    background: linear-gradient(160deg, #3a2b14, #1e1710);
    --fallback-size: 14px;
  }

  .row-copy {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    gap: 4px;
  }

  .row-title {
    overflow: hidden;
    font-size: 15px;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .row-line,
  .row-meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 7px;
    min-width: 0;
    color: var(--muted);
    font-size: 13px;
  }

  .mini-badge {
    padding: 1px 7px;
    border: 1px solid var(--line-strong);
    border-radius: 5px;
    color: var(--ink-2);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.05em;
  }

  .kind-badge {
    padding: 1px 7px;
    border-radius: 5px;
    background: rgb(247 239 227 / 0.08);
    color: var(--ink-2);
    font-size: 11px;
    font-weight: 700;
  }

  .kind-badge.next {
    background: var(--ink);
    color: var(--bg);
  }

  .ep-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .provider {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    color: var(--ink-2);
  }

  .row-arrow {
    flex: none;
    color: var(--ink-2);
    opacity: 0;
    transition: opacity 150ms ease-out;
  }

  .episode-row:hover .row-arrow,
  .row-hit:focus-visible .row-arrow {
    opacity: 1;
  }

  .calendar-skeleton {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .calendar-skeleton .hero {
    display: block;
    min-height: 300px;
    border-radius: var(--radius-panel);
    background: linear-gradient(145deg, var(--raised), #2a2115);
    animation: pulse 1.5s ease-in-out infinite;
    opacity: 0.6;
  }

  .calendar-skeleton .chips {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: 8px;
  }

  .calendar-skeleton .chips span {
    height: 66px;
    border-radius: 12px;
    background: var(--raised);
    animation: pulse 1.5s ease-in-out infinite;
    opacity: 0.5;
  }

  .calendar-skeleton .row {
    display: block;
    height: 92px;
    border-radius: 12px;
    background: var(--raised);
    animation: pulse 1.5s ease-in-out infinite;
    opacity: 0.45;
  }

  @keyframes pulse {
    0%,
    100% {
      opacity: 0.35;
    }
    50% {
      opacity: 0.7;
    }
  }

  @media (max-width: 1180px) {
    .page-title {
      font-size: 48px;
    }

    .calendar-head {
      align-items: flex-start;
      flex-direction: column;
      gap: 12px;
    }

    .head-meta {
      justify-content: flex-start;
    }

    .next-card {
      grid-template-columns: 1fr;
    }

    .next-art {
      min-height: 240px;
    }

    .day-chips {
      grid-template-columns: repeat(4, minmax(0, 1fr));
    }
  }
</style>
