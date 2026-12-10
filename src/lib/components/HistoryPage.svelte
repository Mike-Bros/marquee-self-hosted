<script lang="ts">
  import { onMount } from "svelte";
  import { titleById } from "../data/demo";
  import { thumbUrl } from "../data/tmdb";
  import { formatHistoryDetail, formatHistoryWhen } from "../format";
  import { router } from "../router.svelte";
  import { app } from "../state/app.svelte";
  import type { Title } from "../types";
  import Artwork from "./Artwork.svelte";
  import AttributionFooter from "./AttributionFooter.svelte";
  import DataNotice from "./DataNotice.svelte";
  import Icon from "./Icon.svelte";
  import PageEmpty from "./PageEmpty.svelte";

  interface HistoryRow {
    id: string;
    title: Title;
    detail: string;
    when: string;
  }

  let clearing = $state(false);

  onMount(() => {
    void app.refreshHistory();
  });

  const rows = $derived.by((): HistoryRow[] => {
    if (app.demo) {
      return app.history.flatMap((entry) => {
        const title = titleById(entry.titleId);
        return title
          ? [
              {
                id: entry.id,
                title,
                detail: entry.detail,
                when: entry.when,
              },
            ]
          : [];
      });
    }
    return app.historyEntries.flatMap((entry) => [
      {
        id: entry.id,
        title: entry.title,
        detail: formatHistoryDetail(
          entry.episode,
          entry.completed,
          entry.positionSec,
          entry.durationSec,
        ),
        when: formatHistoryWhen(entry.watchedAt),
      },
    ]);
  });
  const loading = $derived(
    !app.demo && (app.historyState === "loading" || app.historyState === "idle"),
  );
  const failed = $derived(!app.demo && app.historyState === "error");

  async function clearHistory(): Promise<void> {
    clearing = true;
    await app.clearHistory();
    clearing = false;
  }
</script>

<div class="page">
  <header class="history-head">
    <div>
      <p class="eyebrow">Library</p>
      <h1 class="page-title">History</h1>
      <p class="subtitle">
        {app.demo
          ? "Recent activity from the demo catalogue."
          : "Recent activity saved on this device."}
      </p>
    </div>
    {#if rows.length > 0 && !loading}
      <button class="button-line" onclick={() => void clearHistory()} disabled={clearing}>
        <Icon name="trash" size={15} />
        {clearing ? "Clearing..." : "Clear history"}
      </button>
    {/if}
  </header>

  {#if failed}
    <DataNotice
      title="History could not load"
      body={app.historyError}
      actionLabel="Try again"
      onAction={() => void app.refreshHistory(true)}
    />
  {/if}

  {#if loading}
    <p class="sr-only" role="status">Loading history</p>
    <div class="history-skeleton" aria-hidden="true">
      <span></span>
      <span></span>
      <span></span>
    </div>
  {:else if rows.length === 0 && !failed}
    <PageEmpty
      icon="clock"
      title="History is clear"
      body={app.demo
        ? "Continue or mark something watched and it will show up here. This demo keeps history in memory only."
        : "Continue or mark something watched and it will show up here. History stays on this device."}
      primaryLabel="Browse Home"
      onPrimary={() => router.navigate("/home")}
    />
  {:else if rows.length > 0}
    <div class="history-list">
      {#each rows as row (row.id)}
        <a class="history-row" href={`#/detail/${encodeURIComponent(row.title.id)}`}>
          <span class="thumb">
            <Artwork
              src={row.title.backdropPath ? thumbUrl(row.title.backdropPath) : ""}
              alt=""
              title={row.title.title}
              accent={row.title.accent}
              objectPosition="center 38%"
            />
          </span>
          <span class="copy">
            <span class="name">{row.title.title}</span>
            <span class="detail">{row.detail}</span>
          </span>
          <span class="kind">{row.title.kind === "film" ? "Film" : row.title.kind === "series" ? "Series" : "Anime"}</span>
          <span class="when num">{row.when}</span>
          <span class="arrow"><Icon name="arrow-right" size={16} /></span>
        </a>
      {/each}
    </div>
    <p class="note">
      {app.demo
        ? "History is manual in this demo. Jellyfin and Plex sync arrives with the source clients."
        : "History is stored on this device. Jellyfin and Plex sync arrives with the source clients."}
    </p>
  {/if}

  <AttributionFooter flush />
</div>

<style>
  .history-head {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 20px;
    margin-bottom: 24px;
  }

  .subtitle {
    margin-top: 6px;
    color: var(--ink-2);
    font-size: 15px;
  }

  .history-list {
    display: flex;
    flex-direction: column;
    gap: 2px;
    max-width: 980px;
    margin-top: 16px;
  }

  .history-row {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 10px;
    border: 1px solid transparent;
    border-radius: 12px;
    transition:
      border-color 150ms ease-out,
      background-color 150ms ease-out;
  }

  .history-row:hover {
    border-color: var(--line);
    background: rgb(247 239 227 / 0.035);
  }

  .thumb {
    flex: none;
    width: 132px;
    aspect-ratio: 16 / 9;
    overflow: hidden;
    border-radius: var(--radius-art);
    background: linear-gradient(135deg, #3a2b14, #1e1710);
    --fallback-size: 13px;
  }

  .copy {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }

  .name {
    overflow: hidden;
    font-size: 15px;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .detail {
    margin-top: 2px;
    overflow: hidden;
    color: var(--muted);
    font-size: 13px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .kind {
    flex: none;
    padding: 2px 7px;
    border: 1px solid var(--line);
    border-radius: 5px;
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
  }

  .when {
    flex: none;
    min-width: 90px;
    color: var(--muted);
    font-size: 13px;
    text-align: right;
  }

  .arrow {
    flex: none;
    color: var(--muted);
  }

  .note {
    margin-top: 22px;
    color: var(--muted);
    font-size: 13px;
  }

  .history-skeleton {
    display: flex;
    flex-direction: column;
    gap: 8px;
    max-width: 980px;
    margin-top: 16px;
  }

  .history-skeleton span {
    display: block;
    height: 86px;
    border: 1px solid var(--line);
    border-radius: 12px;
    background: var(--panel);
  }

  @media (max-width: 1180px) {
    .page-title {
      font-size: 48px;
    }

    .thumb {
      width: 110px;
    }
  }
</style>
