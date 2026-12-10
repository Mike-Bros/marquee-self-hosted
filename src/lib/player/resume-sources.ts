/**
 * Resume source choice.
 *
 * The ranking is pure: the source that holds the saved progress comes first,
 * then VixSrc, then Aether, then the rest. The resolver turns that order into
 * a real stream row, because a source name alone is not a playable selection.
 */

import {
  extensionList,
  extensionRunPstream,
  extensionVerify,
  setPendingPstreamSelection,
  setPendingStremioSelection,
  stremioAddonList,
  stremioAddonStreams,
  verifyRowState,
  type ExtensionInfo,
  type PstreamPendingSelection,
  type PstreamStream,
  type PstreamVerifyState,
  type StremioAddonInfo,
  type StremioPendingSelection,
} from "../api";
import { router } from "../router.svelte";
import { watchPath } from "./sources";

export interface NamedSource {
  id: string;
  name: string;
}

export type ResumeSourceRank =
  | "saved"
  | "anikoto"
  | "hianime"
  | "vixsrc"
  | "aether"
  | "other";

export interface RankedSource<T extends NamedSource> {
  source: T;
  rank: ResumeSourceRank;
}

const RANK_WEIGHT: Record<ResumeSourceRank, number> = {
  saved: 0,
  anikoto: 1,
  hianime: 2,
  vixsrc: 3,
  aether: 4,
  other: 5,
};

/**
 * The two anime packages the owner uses. These are package ids from the typed
 * extension list, the same ids Rust ranks. No display name or host is involved.
 */
export const ANIME_SOURCE_IDS = [
  "app.marquee.anikoto",
  "app.marquee.hianime",
] as const;

export interface ResumeTarget {
  titleId: string;
  tmdbId: number | null;
  type: "movie" | "series";
  season?: number | null;
  episode?: number | null;
  imdbId?: string | null;
}

export interface ResumeSourceOption {
  key: string;
  kind: "extension" | "stremio";
  label: string;
  rank: ResumeSourceRank;
  detail?: string;
  pstream?: Omit<PstreamPendingSelection, "titleId">;
  stremio?: Omit<StremioPendingSelection, "titleId">;
}

export interface ResumeResolveResult {
  options: ResumeSourceOption[];
  failed: string[];
}

export interface ResumeResolveOptions {
  savedName?: string | null;
  /** Stop after this many playable options. The automatic button uses 1. */
  limit?: number;
  /** Names the source being asked, so the button can say what it is doing. */
  onTrying?: (label: string) => void;
  /** Anime tries AniKoto then HiAnime. Other titles keep VixSrc then Aether. */
  anime?: boolean;
  /**
   * A cumulative snapshot each time a source settles. Anime packs settle
   * concurrently; shows and movies settle in rank order, then the Stremio
   * tail as one step. The final result is unchanged either way.
   */
  onProgress?: (result: ResumeResolveResult) => void;
}

function normalized(value: string): string {
  return value.toLowerCase().replace(/[^a-z0-9]+/g, "");
}

function namesMatch(left: string, right: string): boolean {
  const a = normalized(left);
  const b = normalized(right);
  if (!a || !b) return false;
  if (a === b) return true;
  // "Aether" should find "Aether 2", but a two letter name must not match
  // everything. Four characters is the floor.
  return a.length >= 4 && b.length >= 4 && (a.includes(b) || b.includes(a));
}

export function resumeSourceRank(
  name: string,
  savedName?: string | null,
): ResumeSourceRank {
  if (savedName && namesMatch(name, savedName)) return "saved";
  const key = normalized(name);
  if (key.includes("vixsrc")) return "vixsrc";
  if (key.includes("aether")) return "aether";
  return "other";
}

/**
 * Anime sources are ranked by package id, the same ids Rust ranks. A saved
 * source still wins; no hostname or display name takes part in the decision.
 */
export function animeResumeSourceRank(
  source: NamedSource & { id?: string },
  savedName?: string | null,
): ResumeSourceRank {
  if (savedName && namesMatch(source.name, savedName)) return "saved";
  if (source.id === ANIME_SOURCE_IDS[0]) return "anikoto";
  if (source.id === ANIME_SOURCE_IDS[1]) return "hianime";
  return resumeSourceRank(source.name, null);
}

/**
 * Stable rank: the saved source, VixSrc, Aether, then the order the app
 * already gave (Rust ranks VixSrc before Aether too).
 */
export function rankResumeSources<T extends NamedSource & { id?: string }>(
  sources: readonly T[],
  savedName?: string | null,
  anime = false,
): RankedSource<T>[] {
  return sources
    .map((source, index) => ({
      source,
      rank: anime
        ? animeResumeSourceRank(source, savedName)
        : resumeSourceRank(source.name, savedName),
      index,
    }))
    .sort(
      (left, right) =>
        RANK_WEIGHT[left.rank] - RANK_WEIGHT[right.rank] ||
        left.index - right.index,
    )
    .map(({ source, rank }) => ({ source, rank }));
}

/** Alive first. Unknown is still worth trying, dead is not. */
function pickStream(
  streams: readonly PstreamStream[],
  states: ReadonlyMap<number, PstreamVerifyState>,
): number {
  const alive = streams.findIndex((_, index) => states.get(index) === "alive");
  if (alive >= 0) return alive;
  return streams.findIndex(
    (_, index) => (states.get(index) ?? "unknown") !== "dead",
  );
}

/**
 * Anime asks the two preferred packs at the same time. There is no third pack
 * and no Stremio tail, so concurrency is bounded to two. Each pack resolves
 * and verifies on its own; the caller gets a cumulative snapshot as soon as
 * one settles, instead of waiting for both. The final order is package order,
 * not settle order. The backend's typed EXT_TIMEOUT still bounds each call;
 * no new timer or host is introduced here.
 */
async function resolveAnimeSources(
  sources: readonly RankedSource<ExtensionInfo>[],
  target: ResumeTarget,
  tmdbId: number,
  config: ResumeResolveOptions,
  season: number | null,
  episode: number | null,
  imdbId: string | null,
): Promise<ResumeResolveResult> {
  const pending = sources.map(({ source }) => source.name);
  const settled = new Map<number, ResumeSourceOption>();
  const failedNames = new Set<string>();

  const reportTrying = (): void => {
    if (pending.length > 0) config.onTrying?.(pending.join(" and "));
  };
  const snapshot = (): ResumeResolveResult => ({
    options: [...settled.entries()]
      .sort((left, right) => left[0] - right[0])
      .map(([, option]) => option),
    failed: [...failedNames],
  });
  const publish = (): ResumeResolveResult => {
    const result = snapshot();
    config.onProgress?.(result);
    return result;
  };

  reportTrying();
  await Promise.all(
    sources.map(async ({ source, rank }, index) => {
      try {
        const run = await extensionRunPstream(source.id, {
          tmdbId,
          type: target.type,
          season,
          episode,
          imdbId,
        });
        if (run.pstreams.length === 0) {
          failedNames.add(source.name);
          return;
        }
        const states = new Map<number, PstreamVerifyState>();
        try {
          const verified = await extensionVerify({
            extensionId: source.id,
            tmdbId,
            type: target.type,
            season,
            episode,
            imdbId,
          });
          for (const row of verified.results) {
            states.set(row.index, verifyRowState(row));
          }
        } catch {
          // No answer is not proof of death. Keep the rows as unknown.
        }
        const streamIndex = pickStream(run.pstreams, states);
        const stream = run.pstreams[streamIndex] ?? null;
        if (!stream) {
          failedNames.add(source.name);
          return;
        }
        settled.set(index, {
          key: `extension:${source.id}:${streamIndex}`,
          kind: "extension",
          label: source.name,
          rank,
          detail: stream.sourceLabel?.trim() || stream.kind.toUpperCase(),
          pstream: {
            extensionId: source.id,
            tmdbId,
            type: target.type,
            season,
            episode,
            streamIndex,
            embedIndex: null,
          },
        });
      } catch {
        failedNames.add(source.name);
      } finally {
        const at = pending.indexOf(source.name);
        if (at >= 0) pending.splice(at, 1);
        reportTrying();
        publish();
      }
    }),
  );
  return snapshot();
}

/**
 * Ask the enabled source packages, in rank order, for one playable row each.
 * A package that answers nothing is skipped, not an error. A package that
 * throws is named in `failed` so the UI can say so.
 */
export async function resolveResumeSources(
  target: ResumeTarget,
  config: ResumeResolveOptions = {},
): Promise<ResumeResolveResult> {
  const limit = config.limit ?? Number.POSITIVE_INFINITY;
  const savedName = config.savedName ?? null;
  const anime = config.anime === true;
  const found: ResumeSourceOption[] = [];
  const failed: string[] = [];
  const publishProgress = (): void => {
    config.onProgress?.({ options: [...found], failed: [...failed] });
  };
  const season = target.type === "series" ? (target.season ?? 0) : null;
  const episode = target.type === "series" ? (target.episode ?? 1) : null;
  const imdbId = target.imdbId?.trim() || null;

  if (target.tmdbId !== null && target.tmdbId > 0) {
    let extensions: ExtensionInfo[] = [];
    try {
      extensions = (await extensionList()).filter(
        (entry) =>
          entry.enabled &&
          entry.apiVersion === "1.1" &&
          entry.capabilities.includes("pstream"),
      );
    } catch {
      extensions = [];
    }

    // Anime keeps only the two typed packages, in the owner's order. Every
    // other enabled package stays out of this popover, including a saved one.
    // The order comes from the package ids, not from what a package calls
    // itself or where it appears in the list.
    const candidates = anime
      ? ANIME_SOURCE_IDS.map((id) =>
          extensions.find((entry) => entry.id === id),
        ).filter((entry): entry is ExtensionInfo => Boolean(entry))
      : extensions;

    if (anime) {
      return resolveAnimeSources(
        rankResumeSources(candidates, null, true),
        target,
        target.tmdbId,
        config,
        season,
        episode,
        imdbId,
      );
    }

    for (const { source, rank } of rankResumeSources(
      extensions,
      savedName,
      false,
    )) {
      if (found.length >= limit) break;
      config.onTrying?.(source.name);
      try {
        const run = await extensionRunPstream(source.id, {
          tmdbId: target.tmdbId,
          type: target.type,
          season,
          episode,
          imdbId,
        });
        if (run.pstreams.length === 0) continue;
        const states = new Map<number, PstreamVerifyState>();
        try {
          const verified = await extensionVerify({
            extensionId: source.id,
            tmdbId: target.tmdbId,
            type: target.type,
            season,
            episode,
            imdbId,
          });
          for (const row of verified.results) {
            states.set(row.index, verifyRowState(row));
          }
        } catch {
          // No answer is not proof of death. The rows stay unknown and may
          // still play, so keep them.
        }
        const index = pickStream(run.pstreams, states);
        if (index < 0) continue;
        const stream = run.pstreams[index];
        if (!stream) continue;
        found.push({
          key: `extension:${source.id}:${index}`,
          kind: "extension",
          label: source.name,
          rank,
          detail: stream.sourceLabel?.trim() || stream.kind.toUpperCase(),
          pstream: {
            extensionId: source.id,
            tmdbId: target.tmdbId,
            type: target.type,
            season,
            episode,
            streamIndex: index,
            embedIndex: null,
          },
        });
        publishProgress();
      } catch {
        failed.push(source.name);
        publishProgress();
      }
    }
    // Extension packs have settled in rank order. Publish once more so the
    // caller can name the next stage instead of the last pack it asked.
    publishProgress();
  }

  // The anime path returns early, so this tail only runs for shows and movies.
  if (found.length < limit) {
    config.onTrying?.("Stremio addons");
    let addons: StremioAddonInfo[] = [];
    try {
      addons = (await stremioAddonList()).filter((entry) => entry.enabled);
    } catch {
      addons = [];
    }
    if (addons.length > 0) {
      try {
        const result = await stremioAddonStreams({
          titleId: target.titleId,
          season,
          episode,
        });
        for (const { source, rank } of rankResumeSources(addons, savedName)) {
          if (found.length >= limit) break;
          const index = result.streams.findIndex(
            (stream) => stream.playable && stream.addonId === source.id,
          );
          if (index < 0) continue;
          const playableIndex = result.streams
            .slice(0, index)
            .filter((stream) => stream.playable).length;
          found.push({
            key: `stremio:${source.id}:${playableIndex}`,
            kind: "stremio",
            label: source.name,
            rank,
            detail: result.streams[index]?.name,
            stremio: {
              addonId: source.id,
              videoId: result.videoId,
              streamIndex: playableIndex,
            },
          });
        }
        publishProgress();
      } catch {
        failed.push("Stremio addons");
        publishProgress();
      }
    }
  }

  return { options: found, failed };
}

/** Hand the chosen row to the player and open the watch route. */
export function playResumeSource(
  titleId: string,
  option: ResumeSourceOption,
): boolean {
  if (option.pstream) {
    setPendingPstreamSelection({ ...option.pstream, titleId });
  } else if (option.stremio) {
    setPendingStremioSelection({ ...option.stremio, titleId });
  } else {
    return false;
  }
  router.navigate(watchPath(titleId));
  return true;
}
