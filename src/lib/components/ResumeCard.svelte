<script lang="ts">
  import { providerById } from "../data/demo";
  import { thumbUrl } from "../data/tmdb";
  import {
    formatEpisodeCode,
    formatRemaining,
    positionPercent,
  } from "../format";
  import {
    providerDisplayName,
    resolveProviderTarget,
  } from "../offers";
  import {
    playResumeSource,
    resolveResumeSources,
    type ResumeSourceOption,
  } from "../player/resume-sources";
  import {
    recallResumeSource,
    rememberResumeSource,
  } from "../player/selection-memory";
  import { router } from "../router.svelte";
  import { app } from "../state/app.svelte";
  import { openOfferTarget } from "../state/offer-actions";
  import type { PlaybackProgress, ProviderId, Title } from "../types";
  import Artwork from "./Artwork.svelte";
  import ProviderMark from "./ProviderMark.svelte";
  import SourceModal from "./SourceModal.svelte";

  let {
    title,
    progress,
    sourceLabel,
    providerId,
    season,
    episode,
    mediaHref,
  }: {
    title: Title;
    progress: PlaybackProgress;
    sourceLabel?: string;
    providerId?: ProviderId;
    season?: number;
    episode?: number;
    /** A media-server resume opens the watch route directly. */
    mediaHref?: string;
  } = $props();

  let open = $state(false);
  let status = $state<"loading" | "ready">("ready");
  let options = $state<ResumeSourceOption[]>([]);
  let failed = $state<string[]>([]);
  let trying = $state<string | null>(null);
  let error = $state(false);
  let triggerEl = $state<HTMLButtonElement>();
  let seq = 0;

  const isAnime = $derived(title.kind === "anime");
  const provider = $derived(
    providerId ? providerById(providerId) : undefined,
  );
  const target = $derived(
    mediaHref
      ? null
      : providerId
        ? resolveProviderTarget(providerId, title, app.region)
        : null,
  );
  const remaining = $derived(Math.max(0, progress.totalMin - progress.positionMin));
  const percent = $derived(positionPercent(progress.positionMin, progress.totalMin));
  const meta = $derived(
    (season !== undefined && episode !== undefined
      ? `${formatEpisodeCode(season, episode)} · ${progress.positionMin} of ${progress.totalMin} min`
      : `Film · ${progress.positionMin} of ${progress.totalMin} min`) +
      (sourceLabel ? ` · Continue on ${sourceLabel}` : ""),
  );
  const ariaLabel = $derived(
    mediaHref
      ? `Resume ${title.title}. ${formatRemaining(remaining)}.`
      : `Resume ${title.title}. ${formatRemaining(remaining)}. Choose a source or a provider.`,
  );
  const panelId = $derived(
    `resume-panel-${title.id.replace(/[^a-zA-Z0-9_-]+/g, "-")}`,
  );

  async function togglePanel(): Promise<void> {
    if (mediaHref) {
      router.navigate(mediaHref);
      return;
    }
    if (open) {
      closePanel();
      return;
    }
    open = true;
    void loadOptions();
  }

  async function loadOptions(): Promise<void> {
    const run = ++seq;
    status = "loading";
    options = [];
    failed = [];
    trying = null;
    error = false;
    const saved = sourceLabel ?? recallResumeSource(title.id) ?? null;
    try {
      const result = await resolveResumeSources(
        {
          titleId: title.id,
          tmdbId: title.tmdbId > 0 ? title.tmdbId : null,
          type: title.kind === "film" ? "movie" : "series",
          season: season ?? null,
          episode: episode ?? null,
        },
        {
          savedName: saved,
          anime: isAnime,
          onTrying: (label) => {
            if (run !== seq || !open) return;
            trying = label;
          },
          onProgress: (snapshot) => {
            if (run !== seq || !open) return;
            options = snapshot.options;
            failed = snapshot.failed;
          },
        },
      );
      if (run !== seq || !open) return;
      options = result.options;
      failed = result.failed;
    } catch {
      if (run !== seq || !open) return;
      options = [];
      error = true;
    } finally {
      if (run === seq) status = "ready";
    }
  }

  function closePanel(restoreFocus = true): void {
    if (!open) return;
    open = false;
    seq += 1;
    if (restoreFocus) triggerEl?.focus();
  }

  function handleWindowKeydown(event: KeyboardEvent): void {
    if (!open || event.key !== "Escape") return;
    event.preventDefault();
    closePanel();
  }

  function playOption(option: ResumeSourceOption): void {
    rememberResumeSource(title.id, option.label);
    if (playResumeSource(title.id, option)) closePanel(false);
  }

  function openProvider(): void {
    if (!target) return;
    void openOfferTarget(target, title.id);
    closePanel();
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

{#snippet cardBody()}
  <span class="thumb">
    <Artwork
      src={title.backdropPath ? thumbUrl(title.backdropPath) : ""}
      alt=""
      title={title.title}
      accent={title.accent}
      objectPosition="center 38%"
    />
    {#if provider}
      <span class="prov" aria-label={`On ${provider.name}`}>
        <ProviderMark provider={provider} height={13} showLocalName={false} />
      </span>
    {/if}
    <span class="remain num">
      {formatRemaining(remaining)}
    </span>
    <span class="bar" aria-hidden="true"><i style:width="{percent}%"></i></span>
  </span>
  <span class="copy">
    <span class="name">{title.title}</span>
    <span class="meta num">{meta}</span>
  </span>
{/snippet}

<div class="resume-shell">
  <button
    class="resume-card"
    type="button"
    bind:this={triggerEl}
    aria-haspopup="dialog"
    aria-expanded={open}
    aria-controls={panelId}
    aria-label={open ? `Close resume choices for ${title.title}` : ariaLabel}
    onclick={() => void togglePanel()}
  >
    {@render cardBody()}
  </button>

  {#if open}
    <SourceModal
      id={panelId}
      titleName={title.title}
      {status}
      {options}
      {failed}
      {trying}
      {error}
      providerLabel={target ? providerDisplayName(target.provider) : null}
      detailsHref={`#/detail/${encodeURIComponent(title.id)}`}
      onOpen={playOption}
      onProvider={openProvider}
      onDetails={() => closePanel(false)}
      onCancel={() => closePanel()}
    />
  {/if}
</div>

<style>
  .resume-shell {
    display: block;
    flex: none;
    width: 264px;
  }

  .resume-card {
    display: block;
    width: 100%;
    padding: 0;
    border: 0;
    border-radius: var(--radius-art);
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .thumb {
    position: relative;
    display: block;
    aspect-ratio: 16 / 9;
    overflow: hidden;
    border-radius: var(--radius-art);
    background: linear-gradient(135deg, #3a2b14, #1e1710);
    --provider-filter: none;
    --provider-opacity: 1;
    --art-scale: 1;
    transition: transform 150ms ease-out;
  }

  .thumb::after {
    content: "";
    position: absolute;
    inset: 0;
    z-index: 2;
    border-radius: inherit;
    box-shadow: var(--shadow-soft);
    opacity: 0;
    pointer-events: none;
    transition: opacity 150ms ease-out;
  }

  .resume-card:hover .thumb,
  .resume-card:focus-visible .thumb {
    transform: translateY(-3px);
    --art-scale: 1.02;
  }

  .resume-card:hover .thumb::after,
  .resume-card:focus-visible .thumb::after {
    opacity: 1;
  }

  .prov {
    position: absolute;
    top: 8px;
    left: 8px;
    z-index: 1;
    display: flex;
    align-items: center;
    height: 24px;
    padding: 0 8px;
    border-radius: 7px;
    background: rgb(8 5 2 / 0.74);
  }

  .remain {
    position: absolute;
    bottom: 11px;
    left: 10px;
    z-index: 1;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 3px 9px;
    border-radius: 7px;
    background: rgb(8 5 2 / 0.74);
    color: var(--ink);
    font-size: 13px;
    font-weight: 600;
  }

  .bar {
    position: absolute;
    right: 0;
    bottom: 0;
    left: 0;
    z-index: 3;
    height: 3px;
    background: rgb(247 239 227 / 0.22);
  }

  .bar i {
    display: block;
    height: 100%;
    background: var(--ember);
  }

  .copy {
    display: block;
    padding-top: 8px;
  }

  .name {
    display: block;
    overflow: hidden;
    color: var(--ink);
    font-size: 15px;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .meta {
    display: block;
    margin-top: 2px;
    overflow: hidden;
    color: var(--muted);
    font-size: 13px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

</style>
