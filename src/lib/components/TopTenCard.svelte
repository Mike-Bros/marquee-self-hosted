<script lang="ts">
  import { posterUrl } from "../data/tmdb";
  import type { Title } from "../types";
  import Artwork from "./Artwork.svelte";

  let {
    rank,
    title,
  }: {
    rank: number;
    title: Title;
  } = $props();
</script>

<a class="top-card" href={`#/detail/${title.id}`} aria-label={`Rank ${rank}: ${title.title}`}>
  <span class="rank num" aria-hidden="true">{rank}</span>
  <span class="body">
    <span class="art">
      <Artwork
        src={posterUrl(title.posterPath)}
        alt={`${title.title} poster`}
        title={title.title}
        accent={title.accent}
        width={224}
      />
    </span>
    <span class="name">{title.title}</span>
  </span>
</a>

<style>
  .top-card {
    display: flex;
    flex: none;
    align-items: flex-end;
    width: 208px;
    border-radius: var(--radius-art);
  }

  .rank {
    flex: none;
    margin-right: -14px;
    margin-bottom: 27px;
    color: transparent;
    font-family: var(--font-display);
    font-size: 96px;
    font-weight: 600;
    line-height: 0.72;
    -webkit-text-stroke: 1.5px rgb(247 239 227 / 0.48);
    transition: -webkit-text-stroke-color 150ms ease-out;
  }

  .top-card:hover .rank {
    -webkit-text-stroke-color: rgb(247 239 227 / 0.7);
  }

  .body {
    display: block;
    width: 112px;
    flex: none;
  }

  .art {
    position: relative;
    display: block;
    width: 112px;
    aspect-ratio: 2 / 3;
    overflow: hidden;
    border-radius: var(--radius-art);
    background: linear-gradient(160deg, #3a2b14, #1e1710);
    --fallback-size: 15px;
    --art-scale: 1;
    transition: transform 150ms ease-out;
  }

  .art::after {
    content: "";
    position: absolute;
    inset: 0;
    border-radius: inherit;
    box-shadow: var(--shadow-soft);
    opacity: 0;
    pointer-events: none;
    transition: opacity 150ms ease-out;
  }

  .top-card:hover .art,
  .top-card:focus-visible .art {
    transform: translateY(-3px);
    --art-scale: 1.02;
  }

  .top-card:hover .art::after,
  .top-card:focus-visible .art::after {
    opacity: 1;
  }

  .name {
    display: block;
    margin-top: 8px;
    overflow: hidden;
    color: var(--ink);
    font-size: 13px;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
