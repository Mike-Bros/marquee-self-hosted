import type { MediaKind } from "./types";

export function formatRuntime(totalMin: number): string {
  if (totalMin < 60) return `${totalMin} min`;
  const hours = Math.floor(totalMin / 60);
  const minutes = totalMin % 60;
  return minutes === 0 ? `${hours}h` : `${hours}h ${minutes}m`;
}

export function formatRemaining(totalMin: number): string {
  if (totalMin <= 0) return "Finished";
  if (totalMin >= 100) {
    const hours = Math.floor(totalMin / 60);
    const minutes = totalMin % 60;
    return minutes === 0 ? `${hours}h left` : `${hours}h ${minutes}m left`;
  }
  return `${totalMin} min left`;
}

export function formatYearRange(year: number, endYear?: number): string {
  return endYear ? `${year} to ${endYear}` : String(year);
}

export function formatEpisodeCode(season: number, number: number): string {
  return `S${season} E${number}`;
}

export function formatCount(value: number): string {
  if (value >= 1000) {
    return `${(value / 1000).toFixed(value >= 10000 ? 0 : 1)}k`;
  }
  return String(value);
}

export function clampPercent(value: number): number {
  return Math.min(100, Math.max(0, value));
}

export function positionPercent(positionMin: number, totalMin: number): number {
  if (totalMin <= 0) return 0;
  return clampPercent((positionMin / totalMin) * 100);
}

export function kindLabel(kind: MediaKind): string {
  switch (kind) {
    case "film":
      return "Film";
    case "series":
      return "Series";
    case "anime":
      return "Anime";
    default:
      return "Title";
  }
}

export function pluralize(value: number, singular: string, plural: string): string {
  return value === 1 ? singular : plural;
}

export function dateFromIso(value: string): Date | null {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(value);
  if (!match) return null;
  const year = Number(match[1]);
  const month = Number(match[2]);
  const day = Number(match[3]);
  const date = new Date(year, month - 1, day, 12, 0, 0, 0);
  if (
    date.getFullYear() !== year ||
    date.getMonth() !== month - 1 ||
    date.getDate() !== day
  ) {
    return null;
  }
  return date;
}

export function localDateKey(date = new Date()): string {
  const year = date.getFullYear();
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${year}-${month}-${day}`;
}

export function formatAirDate(value: string): string {
  const date = dateFromIso(value);
  if (!date) return value;
  return new Intl.DateTimeFormat("en-US", {
    weekday: "short",
    month: "short",
    day: "numeric",
  }).format(date);
}

export function formatAirDateLong(value: string): string {
  const date = dateFromIso(value);
  if (!date) return value;
  return new Intl.DateTimeFormat("en-US", {
    weekday: "long",
    month: "long",
    day: "numeric",
  }).format(date);
}

export function dayDifference(value: string, now = new Date()): number | null {
  const date = dateFromIso(value);
  if (!date) return null;
  const today = new Date(now.getFullYear(), now.getMonth(), now.getDate(), 12, 0, 0, 0);
  return Math.round((date.getTime() - today.getTime()) / 86_400_000);
}

export function countdownLabel(value: string, now = new Date()): string {
  const days = dayDifference(value, now);
  if (days === null) return "Date unknown";
  if (days === 0) return "Today";
  if (days === 1) return "Tomorrow";
  if (days > 1) return `in ${days} days`;
  if (days === -1) return "Yesterday";
  return `aired ${Math.abs(days)} days ago`;
}

export function formatHistoryWhen(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds <= 0) return "Unknown time";
  const date = new Date(seconds * 1000);
  const now = new Date();
  const startOfToday = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  const startOfDate = new Date(date.getFullYear(), date.getMonth(), date.getDate());
  const dayDiff = Math.round(
    (startOfToday.getTime() - startOfDate.getTime()) / 86_400_000,
  );
  const time = new Intl.DateTimeFormat("en-US", {
    hour: "numeric",
    minute: "2-digit",
  }).format(date);
  if (dayDiff === 0) return `Today, ${time}`;
  if (dayDiff === 1) return "Yesterday";
  return new Intl.DateTimeFormat("en-US", {
    month: "short",
    day: "numeric",
  }).format(date);
}

export function formatHistoryDetail(
  episode: { season: number; number: number; name: string } | null,
  completed: boolean,
  positionSec: number,
  durationSec: number,
): string {
  if (episode) {
    const code = formatEpisodeCode(episode.season, episode.number);
    return `${code} ${episode.name} ${completed ? "watched" : "paused"}`;
  }
  if (completed) return "Watched";
  if (durationSec > 0) {
    const position = Math.round(positionSec / 60);
    const total = Math.round(durationSec / 60);
    return `Paused at ${position} of ${total} min`;
  }
  return "Viewed";
}

/**
 * A source can name two tracks "English". The first keeps its label; later
 * ones also name the language and their place in the group, so the menu and
 * announcements can tell them apart.
 */
export function disambiguateSubtitleLabels(
  tracks: readonly { label: string; language: string }[],
): string[] {
  const seen = new Map<string, number>();
  return tracks.map((track) => {
    const base = track.label.trim() || track.language.trim() || "Subtitle";
    const count = (seen.get(base) ?? 0) + 1;
    seen.set(base, count);
    if (count === 1) return base;
    const language = track.language.trim();
    return language ? `${base} (${language}-${count})` : `${base} (${count})`;
  });
}

export interface SubtitlePick {
  id: string;
  language: string;
  burnIn?: boolean;
}

const SUBTITLE_LANGUAGE_ALIASES = {
  english: ["en", "eng", "english"],
  spanish: ["es", "spa", "spanish"],
} as const;

/**
 * Language tags arrive as codes ("en-US", "eng") or names ("English"). Only
 * the leading word counts, so "enough" is not English.
 */
function isSubtitleLanguage(
  language: string,
  aliases: readonly string[],
): boolean {
  const primary = /^[a-z]+/i.exec(language.trim())?.[0]?.toLowerCase();
  return primary !== undefined && aliases.includes(primary);
}

/**
 * Which subtitle a plan should start with. A manual choice wins: "off" stays
 * off, and a language is matched by language because track ids change between
 * plans. Otherwise the last used track is remembered, then English, then
 * Spanish, then Off.
 */
export function preferredSubtitleId(
  tracks: readonly SubtitlePick[],
  choice: string | null,
  rememberedId: string,
): string {
  const textTracks = tracks.filter((track) => !track.burnIn);
  if (choice === "off") return "off";
  if (choice !== null) {
    const chosen = textTracks.find((track) => track.language === choice);
    if (chosen) return chosen.id;
  }
  const remembered = textTracks.find((track) => track.id === rememberedId);
  if (remembered) return remembered.id;
  const english = textTracks.find((track) =>
    isSubtitleLanguage(track.language, SUBTITLE_LANGUAGE_ALIASES.english),
  );
  if (english) return english.id;
  const spanish = textTracks.find((track) =>
    isSubtitleLanguage(track.language, SUBTITLE_LANGUAGE_ALIASES.spanish),
  );
  if (spanish) return spanish.id;
  return "off";
}
