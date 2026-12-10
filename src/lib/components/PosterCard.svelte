<script lang="ts">
  import { posterUrl } from "../data/tmdb";
  import { kindLabel } from "../format";
  import { isBuiltinPlayableTitle } from "../player/sources";
  import { app } from "../state/app.svelte";
  import type { Title } from "../types";
  import Artwork from "./Artwork.svelte";
  import Icon from "./Icon.svelte";
  import RatingBadge from "./RatingBadge.svelte";

  let {
    title,
    progressPercent,
    href,
    badge,
    showList = true,
  }: {
    title: Title;
    progressPercent?: number;
    href?: string;
    badge?: string | null;
    showList?: boolean;
  } = $props();

  const inList = $derived(app.isInMyList(title.id));
  const link = $derived(href ?? `#/detail/${title.id}`);
</script>

<article class="poster-card">
  <a class="art-link" href={link} aria-label={`Open ${title.title}`}>
    <span class="art">
      <Artwork
        src={posterUrl(title.posterPath)}
        alt={`${title.title} poster`}
        title={title.title}
        accent={title.accent}
        width={296}
      />
      {#if badge === null}
        <span class="sr-only">No score</span>
      {:else if badge}
        <span class="score num">{badge}</span>
      {:else if isBuiltinPlayableTitle(title.id)}
        <span class="score public-domain">Public domain</span>
      {:else}
        <span class="rating-slot">
          <RatingBadge score={title.score} />
        </span>
      {/if}
      {#if progressPercent !== undefined && progressPercent > 0}
        <span class="bar" aria-hidden="true"><i style:width="{progressPercent}%"></i></span>
      {/if}
    </span>
    <span class="name">{title.title}</span>
    <span class="meta num">{title.year || "Year TBA"} · {kindLabel(title.kind)}</span>
  </a>
  {#if showList}
    <button
      class="list-pill"
      aria-pressed={inList}
      aria-label={inList ? `Remove ${title.title} from My List` : `Add ${title.title} to My List`}
      onclick={() => app.toggleMyList(title)}
    >
      <Icon name="bookmark" size={12} />
      <span>{inList ? "In My List" : "My List"}</span>
    </button>
  {/if}
</article>

<style>
  .poster-card {
    flex: none;
    width: 148px;
  }

  .art-link {
    display: block;
    border-radius: var(--radius-art);
  }

  .art {
    position: relative;
    display: block;
    aspect-ratio: 2 / 3;
    overflow: hidden;
    border-radius: var(--radius-art);
    background: linear-gradient(160deg, #3a2b14, #1e1710);
    --fallback-size: 18px;
    --art-scale: 1;
    transition: transform 150ms ease-out;
  }

  .art::after {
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

  .art-link:hover .art,
  .art-link:focus-visible .art {
    transform: translateY(-3px);
    --art-scale: 1.02;
  }

  .art-link:hover .art::after,
  .art-link:focus-visible .art::after {
    opacity: 1;
  }

  .rating-slot {
    position: absolute;
    top: 8px;
    right: 8px;
    z-index: 1;
  }

  .score {
    position: absolute;
    top: 8px;
    right: 8px;
    z-index: 1;
    padding: 3px 8px;
    border-radius: 7px;
    background: rgb(8 5 2 / 0.76);
    color: var(--ink);
    font-size: 13px;
    font-weight: 600;
    letter-spacing: 0.01em;
  }

  .score.public-domain {
    color: var(--champagne);
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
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

  .name {
    display: block;
    margin-top: 8px;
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

  .list-pill {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin-top: 6px;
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

  .list-pill:hover,
  .list-pill[aria-pressed="true"] {
    border-color: var(--ink-2);
    color: var(--ink);
  }
</style>
