<script lang="ts">
  import { thumbUrl } from "../data/tmdb";
  import { formatRuntime, positionPercent } from "../format";
  import { watchPath } from "../player/sources";
  import { app } from "../state/app.svelte";
  import type { Title } from "../types";
  import Artwork from "./Artwork.svelte";
  import Icon from "./Icon.svelte";

  let { title }: { title: Title } = $props();

  const progress = $derived(app.getProgress(title.id));
  const percent = $derived(
    progress ? positionPercent(progress.positionMin, progress.totalMin) : 0,
  );
  const started = $derived(
    progress !== undefined && progress.positionMin > 0 && percent < 90,
  );
</script>

<article class="pd-card">
  <a
    class="art"
    href={`#/detail/${encodeURIComponent(title.id)}`}
    aria-label={`Open ${title.title}`}
  >
    <Artwork
      src={title.backdropPath ? thumbUrl(title.backdropPath) : ""}
      alt=""
      title={title.title}
      accent={title.accent}
      objectPosition="center 38%"
    />
    <span class="mark">Public domain</span>
    <span class="runtime num">{formatRuntime(title.runtimeMin ?? 0)}</span>
    {#if percent > 0}
      <span class="bar" aria-hidden="true"><i style:width="{percent}%"></i></span>
    {/if}
  </a>
  <div class="copy">
    <div class="text">
      <span class="name">{title.title}</span>
      <span class="meta num">
        {title.year} · Internet Archive · Free to stream
      </span>
    </div>
    <a
      class="play"
      href={`#${watchPath(title.id)}`}
      aria-label={`${started ? "Resume" : "Play"} ${title.title} in Marquee`}
    >
      <Icon name="play" size={14} />
      <span>{started ? "Resume" : "Play"}</span>
    </a>
  </div>
</article>

<style>
  .pd-card {
    flex: none;
    width: 300px;
  }

  .art {
    position: relative;
    display: block;
    aspect-ratio: 16 / 9;
    overflow: hidden;
    border-radius: var(--radius-art);
    background: linear-gradient(135deg, #3a2b14, #1e1710);
    --art-scale: 1;
    transition: transform 150ms ease-out;
  }

  .art:hover,
  .art:focus-visible {
    transform: translateY(-3px);
    --art-scale: 1.02;
  }

  .mark {
    position: absolute;
    top: 9px;
    left: 9px;
    padding: 3px 7px;
    border: 1px solid rgb(232 196 122 / 0.5);
    border-radius: 20px;
    background: rgb(8 5 2 / 0.74);
    color: var(--champagne);
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .runtime {
    position: absolute;
    right: 9px;
    bottom: 9px;
    padding: 3px 7px;
    border-radius: 6px;
    background: rgb(8 5 2 / 0.76);
    color: var(--ink);
    font-size: 12px;
    font-weight: 600;
  }

  .bar {
    position: absolute;
    right: 0;
    bottom: 0;
    left: 0;
    z-index: 2;
    height: 3px;
    background: rgb(247 239 227 / 0.22);
  }

  .bar i {
    display: block;
    height: 100%;
    background: var(--ember);
  }

  .copy {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 9px;
  }

  .text {
    min-width: 0;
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

  .play {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: 5px;
    height: 34px;
    margin-left: auto;
    padding: 0 13px;
    border: 1px solid rgb(245 165 36 / 0.42);
    border-radius: 999px;
    background: rgb(245 165 36 / 0.12);
    color: var(--ember-2);
    font-size: 13px;
    font-weight: 600;
  }

  .play:hover {
    border-color: var(--ember);
    background: rgb(245 165 36 / 0.2);
    color: var(--ink);
  }
</style>
