import type { CatalogueContinueEntry, CatalogueTitle } from "../api";
import { catalogue } from "../data/catalogue.svelte";
import { formatAirDate } from "../format";
import type { PlaybackProgress, ProviderId } from "../types";
import { app } from "./app.svelte";
import { continueWatching } from "./continue.svelte";

export interface ResumeView {
  title: CatalogueTitle;
  progress: PlaybackProgress;
  sourceLabel?: string;
  providerId?: ProviderId;
  season?: number;
  episode?: number;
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

    this.resume = resume;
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
