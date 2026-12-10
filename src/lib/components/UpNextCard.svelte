<script lang="ts">
  import { providerById } from "../data/demo";
  import { thumbUrl } from "../data/tmdb";
  import { formatEpisodeCode } from "../format";
  import { resolveProviderTarget } from "../offers";
  import { app } from "../state/app.svelte";
  import { openOfferTarget } from "../state/offer-actions";
  import type { UpNextView } from "../state/home.svelte";
  import Artwork from "./Artwork.svelte";
  import Icon from "./Icon.svelte";

  let {
    item,
    sourceLabel,
  }: {
    item: UpNextView;
    sourceLabel?: string;
  } = $props();

  const provider = $derived(
    item.providerId ? providerById(item.providerId) : undefined,
  );
  const target = $derived(
    item.providerId
      ? resolveProviderTarget(item.providerId, item.title, app.region)
      : null,
  );
  const inList = $derived(app.isInMyList(item.title.id));
  const meta = $derived(
    [
      item.title.title,
      provider?.name,
      sourceLabel ? `Continue on ${sourceLabel}` : undefined,
      item.airDate ? `aired ${item.airDate}` : undefined,
    ]
      .filter((part): part is string => Boolean(part))
      .join(" · "),
  );
</script>

<article class="up-card" class:watched={item.watched}>
  <a
    class="card-link"
    href={`#/detail/${encodeURIComponent(item.title.id)}`}
    aria-label={`Open ${item.title.title} details for ${formatEpisodeCode(item.season, item.number)} ${item.episodeTitle}`}
  >
    <span class="thumb">
      <Artwork
        src={item.stillPath ? thumbUrl(item.stillPath) : ""}
        alt=""
        title={item.episodeTitle}
        accent={item.title.accent}
        objectPosition="center 40%"
      />
      <span class="ep num">{formatEpisodeCode(item.season, item.number)}</span>
      {#if item.flag === "next"}
        <span class="flag next">NEXT</span>
      {:else if item.flag === "new"}
        <span class="flag new">NEW</span>
      {/if}
    </span>
    <span class="copy">
      <span class="name">{item.episodeTitle}</span>
      <span class="meta">{meta}</span>
    </span>
  </a>
  <div class="track-row">
    <span class="track" class:is-watched={item.watched}>
      {#if item.watched}
        <Icon name="check" size={13} />
        <span>Watched · in History</span>
      {:else}
        <span class="dot" aria-hidden="true"></span>
        <span>Unwatched</span>
      {/if}
    </span>
    {#if target}
      <button
        class="handoff-pill"
        aria-label={`${target.label} for ${item.title.title} ${formatEpisodeCode(item.season, item.number)}. Opens in your browser.`}
        title={`${target.label} (opens in your browser)`}
        onclick={() => {
          void openOfferTarget(target, item.title.id);
        }}
      >
        <Icon name="external" size={12} />
        <span>{target.label}</span>
      </button>
    {/if}
    <button
      class="list-pill"
      aria-pressed={inList}
      aria-label={inList ? `Remove ${item.title.title} from My List` : `Add ${item.title.title} to My List`}
      onclick={() => {
        void app.toggleMyList(item.title);
      }}
    >
      <Icon name="bookmark" size={12} />
      <span>{inList ? "In My List" : "My List"}</span>
    </button>
  </div>
</article>

<style>
  .up-card {
    flex: none;
    width: 264px;
  }

  .card-link {
    display: block;
    border-radius: var(--radius-art);
  }

  .thumb {
    position: relative;
    display: block;
    aspect-ratio: 16 / 9;
    overflow: hidden;
    border-radius: var(--radius-art);
    background: linear-gradient(135deg, #3a2b14, #1e1710);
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

  .up-card:hover .thumb {
    transform: translateY(-3px);
    --art-scale: 1.02;
  }

  .up-card:hover .thumb::after {
    opacity: 1;
  }

  .watched .thumb :global(img) {
    opacity: 0.78;
  }

  .ep {
    position: absolute;
    top: 8px;
    left: 8px;
    z-index: 1;
    padding: 3px 9px;
    border-radius: 7px;
    background: rgb(8 5 2 / 0.76);
    color: var(--ink);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.08em;
  }

  .flag {
    position: absolute;
    top: 8px;
    right: 8px;
    z-index: 1;
    padding: 3px 9px;
    border-radius: 7px;
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.08em;
  }

  .flag.next,
  .flag.new {
    background: var(--ink);
    color: var(--bg);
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

  .track-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin-top: 6px;
  }

  .track {
    display: inline-flex;
    flex: 1;
    align-items: center;
    gap: 5px;
    min-width: 0;
    overflow: hidden;
    color: var(--muted);
    font-size: 13px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .track.is-watched {
    color: var(--ink-2);
  }

  .dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--muted);
  }

  .list-pill {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: 4px;
    padding: 3px 7px;
    border: 1px solid var(--line-strong);
    border-radius: 20px;
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    transition:
      border-color 150ms ease-out,
      color 150ms ease-out;
  }

  .handoff-pill {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: 4px;
    padding: 3px 7px;
    border: 1px solid var(--line-strong);
    border-radius: 20px;
    color: var(--ink-2);
    font-size: 11px;
    font-weight: 600;
    transition:
      border-color 150ms ease-out,
      color 150ms ease-out;
  }

  .handoff-pill:hover,
  .list-pill:hover,
  .list-pill[aria-pressed="true"] {
    border-color: var(--ink-2);
    color: var(--ink);
  }
</style>
