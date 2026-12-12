import {
  mediaContinueList,
  type CatalogueContinueEntry,
  type CatalogueTitle,
  type MediaContinueEntry,
} from "../api";
import { catalogue } from "../data/catalogue.svelte";
import { formatAirDate } from "../format";
import { mediaItemToTitle } from "../jellyfin";
import { watchPath } from "../player/sources";
import type { PlaybackProgress, ProviderId, Title } from "../types";
import { app } from "./app.svelte";
import { continueWatching } from "./continue.svelte";

export interface ResumeView {
  title: Title;
  progress: PlaybackProgress;
  sourceLabel?: string;
  providerId?: ProviderId;
  season?: number;
  episode?: number;
  /** Set for a media-server entry: the watch route that resumes it. */
  mediaHref?: string;
  updatedAt: number;
}

export interface UpNextView {
  id: string;
  title: CatalogueTitle;
  sourceLabel?: string;
  providerId?: ProviderId;
  season: number;
  number: number;
  episodeTitle: string;
  airDate: string;
  stillPath: string;
  flag: "next" | "new" | null;
  watched: boolean;
}

function providerFor(title: CatalogueTitle): ProviderId | undefined {
  return (
    title.availability.find((item) => item.type === "stream")?.providerId ??
    title.providers[0]
  );
}

function progressFor(entry: CatalogueContinueEntry): PlaybackProgress | undefined {
  const overlay = app.getProgress(entry.title.id);
  if (overlay) return overlay;
  const summary = entry.progress;
  if (!summary || summary.durationSec <= 0) return undefined;
  return {
    positionMin: Math.round(summary.positionSec / 60),
    totalMin: Math.round(summary.durationSec / 60),
  };
}

function isPartial(entry: CatalogueContinueEntry): boolean {
  const progress = progressFor(entry);
  if (!progress) return false;
  if (progress.positionMin <= 0 || progress.positionMin >= progress.totalMin) {
    return false;
  }
  const summary = entry.progress;
  if (!summary) return false;
  const threshold = entry.title.kind === "film" ? 90 : 80;
  return summary.percent < threshold && summary.positionSec > 0;
}

function toResume(entry: CatalogueContinueEntry): ResumeView | undefined {
  const progress = progressFor(entry);
  if (!progress) return undefined;
  return {
    title: entry.title,
    progress,
    sourceLabel: entry.sourceLabel,
    providerId: providerFor(entry.title),
    season: entry.progress?.season ?? undefined,
    episode: entry.progress?.episode ?? undefined,
    updatedAt: entry.updatedAt,
  };
}

/**
 * Media artwork arrives as a same-origin proxy path such as `/media/<id>/...`.
 * The card pipeline expects either a TMDB path or an absolute URL, so make the
 * same-origin path absolute before it reaches that prefixing step.
 */
function mediaArtworkUrl(path: string | null | undefined): string {
  if (!path) return "";
  if (/^https?:\/\//i.test(path)) return path;
  if (typeof window === "undefined") return path;
  return new URL(path, window.location.origin).toString();
}

/**
 * One saved media-server position as a Continue watching card. The card
 * resumes through the watch route, where the playback plan reads the same
 * tenant-scoped media_playback row. A server without a stored token is
 * skipped: its card could not play.
 */
function toMediaResume(entry: MediaContinueEntry): ResumeView | undefined {
  if (entry.positionSec <= 0 || entry.durationSec <= 0 || entry.percent >= 90) {
    return undefined;
  }
  if (!["movie", "series", "episode"].includes(entry.item.kind)) {
    return undefined;
  }
  const server = app.mediaServers.find((item) => item.id === entry.serverId);
  if (!server?.tokenPresent) return undefined;
  const title = mediaItemToTitle(entry.item);
  title.posterPath = mediaArtworkUrl(title.posterPath);
  title.backdropPath = mediaArtworkUrl(title.backdropPath || title.posterPath);
  return {
    title,
    progress: {
      positionMin: Math.round(entry.positionSec / 60),
      totalMin: Math.round(entry.durationSec / 60),
    },
    sourceLabel: entry.serverName,
    providerId: entry.serverKind,
    season: entry.item.season ?? undefined,
    episode: entry.item.episode ?? undefined,
    mediaHref: watchPath(entry.id),
    updatedAt: entry.updatedAt,
  };
}

function toUpNext(entry: CatalogueContinueEntry): UpNextView | undefined {
  const next = entry.nextEpisode;
  if (!next) return undefined;
  return {
    id: next.episodeId,
    title: entry.title,
    sourceLabel: entry.sourceLabel,
    providerId: providerFor(entry.title),
    season: next.season,
    number: next.episode,
    episodeTitle: next.name || `Episode ${next.episode}`,
    airDate: next.airDate ? formatAirDate(next.airDate) : "",
    stillPath: next.stillPath ?? entry.title.backdropPath,
    flag: "next",
    watched: false,
  };
}

class HomeStore {
  status = $state<"idle" | "loading" | "ready">("idle");
  resume = $state<ResumeView[]>([]);
  upNext = $state<UpNextView[]>([]);
  continueError = $state("");
  continueOffline = $state(false);
  continueStale = $state(false);
  private seq = 0;

  async load(): Promise<void> {
    const seq = ++this.seq;
    this.status = "loading";
    this.continueError = "";
    this.continueOffline = false;
    this.continueStale = false;
    await app.initRuntime();
    await catalogue.load(true);
    if (seq !== this.seq) return;

    await continueWatching.load(true);
    if (seq !== this.seq) return;

    this.continueError = continueWatching.error;
    this.continueOffline = continueWatching.offline;
    this.continueStale = continueWatching.stale;

    const resume: ResumeView[] = [];
    const upNext: UpNextView[] = [];
    const seen = new Set<string>();

    // The media companion is best effort: a failure leaves the catalogue
    // entries in place instead of emptying the rail.
    const mediaResume: ResumeView[] = [];
    try {
      const mediaEntries = await mediaContinueList({ limit: 20 });
      if (seq !== this.seq) return;
      for (const entry of mediaEntries) {
        const item = toMediaResume(entry);
        if (item) mediaResume.push(item);
      }
    } catch {
      if (seq !== this.seq) return;
    }

    for (const entry of continueWatching.entries) {
      if (seen.has(entry.title.id)) continue;
      if (isPartial(entry)) {
        const item = toResume(entry);
        if (item) {
          resume.push(item);
          seen.add(entry.title.id);
        }
      }
    }

    for (const entry of continueWatching.entries) {
      if (seen.has(entry.title.id)) continue;
      const item = toUpNext(entry);
      if (item) {
        upNext.push(item);
        seen.add(entry.title.id);
      }
    }

    this.resume = [...mediaResume, ...resume].sort(
      (left, right) => right.updatedAt - left.updatedAt,
    );
    this.upNext = upNext;
    this.status = "ready";
  }

  reset(): void {
    this.seq += 1;
    this.status = "idle";
    this.resume = [];
    this.upNext = [];
    this.continueError = "";
    this.continueOffline = false;
    this.continueStale = false;
  }
}

export const home = new HomeStore();
