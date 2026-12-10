<script lang="ts">
  import { onMount } from "svelte";
  import { backdropUrl, logoUrl } from "../data/tmdb";
  import { resolveImageUrl } from "../images";
  import RatingBadge from "./RatingBadge.svelte";
  import {
    formatRemaining,
    formatRuntime,
    formatYearRange,
    kindLabel,
    positionPercent,
    pluralize,
  } from "../format";
  import { router } from "../router.svelte";
  import { app } from "../state/app.svelte";
  import { openOfferTarget } from "../state/offer-actions";
  import {
    providerDisplayName,
    resolveTitleHandoff,
  } from "../offers";
  import type { PlaybackProgress, Title } from "../types";
  import Artwork from "./Artwork.svelte";
  import Icon from "./Icon.svelte";

  let {
    title,
    progress,
    eyebrow,
  }: {
    title: Title;
    progress?: PlaybackProgress;
    eyebrow?: string;
  } = $props();

  let paused = $state(false);
  let loadedLogoSrc = $state("");
  let failedLogoSrc = $state("");
  let displayLogoSrc = $state("");

  const inList = $derived(app.isInMyList(title.id));
  const logoSrc = $derived(title.logoPath ? logoUrl(title.logoPath) : "");
  const hasLogo = $derived(logoSrc !== "" && failedLogoSrc !== logoSrc);
  const logoLoaded = $derived(
    hasLogo && displayLogoSrc !== "" && loadedLogoSrc === displayLogoSrc,
  );
  const remaining = $derived(
    progress ? Math.max(0, progress.totalMin - progress.positionMin) : 0,
  );
  const started = $derived(
    progress !== undefined && progress.positionMin > 0 && remaining > 0,
  );
  const target = $derived(
    resolveTitleHandoff(title, app.region, app.subscribed),
  );
  const actionLabel = $derived.by(() => {
    if (!target) return "Where to watch";
    if (started && progress) {
      const left = formatRemaining(remaining);
      return target.providerNamed
        ? `Continue on ${providerDisplayName(target.provider)} · ${left}`
        : `Where to watch · ${left}`;
    }
    return target.label;
  });
  const actionAria = $derived(
    target
      ? `${title.title}: ${actionLabel}. Opens in your browser.`
      : `Where to watch ${title.title}`,
  );
  const progressWidth = $derived(
    progress ? positionPercent(progress.positionMin, progress.totalMin) : 0,
  );
  const metaRuntime = $derived.by(() => {
    if (title.kind === "film" && title.runtimeMin) {
      return formatRuntime(title.runtimeMin);
    }
    if (title.seasonCount && title.episodeCount) {
      return `${title.seasonCount} ${pluralize(title.seasonCount, "season", "seasons")} · ${title.episodeCount} episodes`;
    }
    if (title.avgEpisodeMin) {
      return `${formatRuntime(title.avgEpisodeMin)} per episode`;
    }
    return undefined;
  });

  onMount(() => {
    const onBlur = () => {
      paused = true;
    };
    const onFocus = () => {
      paused = false;
    };
    const onVisibility = () => {
      paused = document.hidden;
    };
    window.addEventListener("blur", onBlur);
    window.addEventListener("focus", onFocus);
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      window.removeEventListener("blur", onBlur);
      window.removeEventListener("focus", onFocus);
      document.removeEventListener("visibilitychange", onVisibility);
    };
  });

  $effect(() => {
    const source = logoSrc;
    loadedLogoSrc = "";
    displayLogoSrc = "";
    if (!source) return;

    let active = true;
    void resolveImageUrl(source, 520).then((resolved) => {
      if (active) displayLogoSrc = resolved;
    });
    return () => {
      active = false;
    };
  });

  function handleLogoLoad(event: Event): void {
    const image = event.currentTarget;
    if (image instanceof HTMLImageElement) {
      loadedLogoSrc = image.src;
    }
  }

  function handleLogoError(event: Event): void {
    const image = event.currentTarget;
    if (image instanceof HTMLImageElement) {
      failedLogoSrc = logoSrc;
    }
  }
</script>

<section class="hero" aria-label="Spotlight">
  <div class="drift" class:paused>
    {#key title.id}
      <div class="hero-art">
        <Artwork
          src={title.backdropPath ? backdropUrl(title.backdropPath) : ""}
          alt=""
          title={title.title}
          accent={title.accent}
          loading="eager"
          objectPosition="center 34%"
          showFallbackTitle={false}
        />
      </div>
    {/key}
  </div>
  <div class="scrim" aria-hidden="true"></div>
  <div class="wash" aria-hidden="true"></div>
  <div class="grain" aria-hidden="true"></div>

  <div class="hero-body">
    <p class="eyebrow">{eyebrow ?? `TMDB trending today · ${kindLabel(title.kind)}`}</p>

    <h1 class="logo-slot">
      <span class="title-fallback" class:logo-ready={hasLogo && logoLoaded}>
        {title.title}
      </span>
      {#if hasLogo && displayLogoSrc}
        <img
          class="title-logo"
          class:loaded={logoLoaded}
          src={displayLogoSrc}
          alt=""
          onload={handleLogoLoad}
          onerror={handleLogoError}
        />
      {/if}
    </h1>

    <div class="meta">
      <RatingBadge score={title.score} size="meta" />
      <span class="sep" aria-hidden="true">·</span>
      <span class="num">{formatYearRange(title.year, title.endYear)}</span>
      <span class="pill">{title.certification}</span>
      {#if metaRuntime}
        <span class="num">{metaRuntime}</span>
      {/if}
    </div>

    <div class="actions">
      <button
        class="button-paper hero-primary"
        onclick={() => {
          if (target) {
            void openOfferTarget(target, title.id);
          } else {
            router.navigate(`/detail/${encodeURIComponent(title.id)}?watch=1`);
          }
        }}
        title={target
          ? `${actionLabel} (opens in your browser)`
          : `Open ${title.title} details`}
        aria-label={actionAria}
      >
        <Icon name={target ? "external" : "info"} size={17} />
        <span>{actionLabel}</span>
      </button>
      <button
        class="button-glass hero-list"
        aria-pressed={inList}
        aria-label={inList ? `Remove ${title.title} from My List` : `Add ${title.title} to My List`}
        title={inList ? "In My List" : "Add to My List"}
        onclick={() => app.toggleMyList(title)}
      >
        <Icon name="bookmark" size={19} />
      </button>
    </div>

    {#if started && progress}
      <div class="hero-track" role="img" aria-label={`Watched ${progress.positionMin} of ${progress.totalMin} minutes`}>
        <i style:width="{progressWidth}%"></i>
      </div>
    {/if}
  </div>
</section>

<style>
  .hero {
    position: relative;
    height: 480px;
    overflow: hidden;
    isolation: isolate;
  }

  .drift {
    position: absolute;
    inset: -3%;
    animation: drift 14s ease-in-out infinite alternate;
  }

  .drift.paused {
    animation-play-state: paused;
  }

  .hero-art {
    position: absolute;
    inset: 0;
    --fallback-size: 56px;
    animation: hero-fade 600ms ease-out;
  }

  .scrim,
  .wash,
  .grain {
    position: absolute;
    inset: 0;
    pointer-events: none;
  }

  .scrim {
    background:
      linear-gradient(90deg, rgb(8 5 2 / 0.93) 0%, rgb(8 5 2 / 0.7) 34%, rgb(8 5 2 / 0.15) 62%, transparent 80%),
      linear-gradient(0deg, rgb(8 5 2 / 0.94) 0%, transparent 46%);
  }

  .wash {
    background: radial-gradient(620px 300px at 16% 84%, rgb(245 165 36 / 0.16), transparent 65%);
  }

  .grain {
    opacity: 0.5;
    mix-blend-mode: overlay;
    background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='120' height='120'%3E%3Cfilter id='n'%3E%3CfeTurbulence type='fractalNoise' baseFrequency='.9' numOctaves='2'/%3E%3CfeColorMatrix values='0 0 0 0 1 0 0 0 0 1 0 0 0 0 1 0 0 0 .05 0'/%3E%3C/filter%3E%3Crect width='120' height='120' filter='url(%23n)'/%3E%3C/svg%3E");
  }

  .hero-body {
    position: absolute;
    right: 24px;
    bottom: 30px;
    left: 24px;
    z-index: 2;
    max-width: 570px;
  }

  .eyebrow {
    color: var(--ink-2);
  }

  .logo-slot {
    position: relative;
    display: flex;
    align-items: center;
    min-height: 104px;
    max-width: 520px;
    margin: 12px 0 10px;
  }

  .title-logo {
    position: absolute;
    top: 50%;
    left: 0;
    width: auto;
    max-width: 520px;
    max-height: 104px;
    object-fit: contain;
    object-position: left center;
    opacity: 0;
    transform: translateY(-50%);
    transition: opacity 200ms ease-out;
  }

  .title-logo.loaded {
    opacity: 1;
  }

  .title-fallback {
    position: relative;
    z-index: 1;
    max-width: 540px;
    font-family: var(--font-display);
    font-size: 56px;
    font-weight: 600;
    line-height: 1.02;
    letter-spacing: 0.005em;
    text-wrap: balance;
    transition: opacity 180ms ease-out;
  }

  .title-fallback.logo-ready {
    opacity: 0;
  }

  .meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 9px;
    margin-bottom: 16px;
    color: var(--ink-2);
    font-size: 13px;
  }

  .sep {
    color: var(--muted);
  }

  .pill {
    padding: 1px 6px;
    border: 1px solid var(--line-strong);
    border-radius: 5px;
    color: var(--ink-2);
    font-size: 11px;
    font-weight: 600;
  }

  .actions {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .hero-primary {
    font-size: 15px;
  }

  .hero-list[aria-pressed="true"] {
    border-color: var(--ink-2);
    background: rgb(247 239 227 / 0.14);
  }

  .hero-list[aria-pressed="true"] :global(svg path) {
    fill: currentColor;
  }

  .hero-track {
    width: 340px;
    max-width: 100%;
    height: 3px;
    margin-top: 14px;
    overflow: hidden;
    border-radius: 3px;
    background: rgb(247 239 227 / 0.2);
  }

  .hero-track i {
    display: block;
    height: 100%;
    border-radius: 3px;
    background: var(--ember);
  }

  @keyframes drift {
    from {
      transform: scale(1);
    }
    to {
      transform: scale(1.04);
    }
  }

  @keyframes hero-fade {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .drift {
      animation: none;
    }
  }
</style>
