import type { MediaItem, MediaItemKind, MediaServerSummary } from "./api";
import { isPlexItemId, plexItemPath } from "./plex";
import type { MediaKind, Title } from "./types";

const JELLYFIN_ACCENT = "#1d4f5c";
const PLEX_ACCENT = "#6b4a12";
const JELLYFIN_PREFIX = "jellyfin:";

export type MediaItemProvider = "jellyfin" | "plex";

export function mediaItemProvider(item: MediaItem): MediaItemProvider {
  return isPlexItemId(item.id) ? "plex" : "jellyfin";
}

export function jellyfinBoundaryId(serverId: string, itemId: string): string {
  return `${JELLYFIN_PREFIX}${serverId}:${itemId}`;
}

export function isJellyfinItemId(value: string): boolean {
  return value.startsWith(JELLYFIN_PREFIX);
}

/** Parse `jellyfin:<serverId>:<itemId>` without treating the item id as a number. */
export function parseJellyfinItemId(
  value: string,
): { serverId: string; itemId: string } | null {
  if (!isJellyfinItemId(value)) return null;
  const rest = value.slice(JELLYFIN_PREFIX.length);
  const split = rest.indexOf(":");
  if (split <= 0 || split >= rest.length - 1) return null;
  return {
    serverId: rest.slice(0, split),
    itemId: rest.slice(split + 1),
  };
}

export function jellyfinKindLabel(kind: MediaItemKind): string {
  switch (kind) {
    case "movie":
      return "Film";
    case "series":
      return "Series";
    case "season":
      return "Season";
    case "episode":
      return "Episode";
    case "view":
      return "Library";
    default:
      return "Folder";
  }
}

export function mediaItemKind(kind: MediaItemKind): MediaKind {
  return kind === "movie" ? "film" : "series";
}

/** Map a media server item onto the existing poster card contract. */
export function mediaItemToTitle(item: MediaItem): Title {
  const provider = mediaItemProvider(item);
  return {
    id: item.id,
    tmdbId: 0,
    kind: mediaItemKind(item.kind),
    title: item.title,
    year: item.year ?? 0,
    certification: "",
    runtimeMin: item.runtimeSec ? Math.max(1, Math.round(item.runtimeSec / 60)) : undefined,
    status: provider === "plex" ? "On Plex" : "On Jellyfin",
    network: provider === "plex" ? "Plex" : "Jellyfin",
    creators: [],
    cast: [],
    genres: [],
    synopsis: item.overview ?? "",
    score: 0,
    votes: 0,
    posterPath: item.posterUrl ?? "",
    backdropPath: item.backdropUrl ?? "",
    accent: provider === "plex" ? PLEX_ACCENT : JELLYFIN_ACCENT,
    providers: [provider],
    availability: [{ providerId: provider, type: "local" }],
  };
}

export function mediaItemHref(item: MediaItem): string {
  if (isPlexItemId(item.id)) return plexItemPath(item.serverId, item.itemId);
  return jellyfinItemPath(item.serverId, item.itemId);
}

export function jellyfinItemHref(item: MediaItem): string {
  return mediaItemHref(item);
}

export function jellyfinWebItemUrl(baseUrl: string, itemId: string): string {
  return `${baseUrl.replace(/\/+$/, "")}/web/#/details?id=${encodeURIComponent(itemId)}`;
}

export function jellyfinItemPath(serverId: string, itemId: string): string {
  return `#/jellyfin/${encodeURIComponent(serverId)}/${encodeURIComponent(itemId)}`;
}

export function hostFromUrl(value: string): string {
  const candidate = value.includes("://") ? value : `http://${value}`;
  try {
    return new URL(candidate).host;
  } catch {
    return value.trim();
  }
}

/** A local string policy that mirrors the Rust grant check for the setup form. */
export function isPrivateHostInput(value: string): boolean {
  const candidate = value.includes("://") ? value : `http://${value}`;
  let host: string;
  try {
    host = new URL(candidate).hostname.trim().toLowerCase().replace(/\.$/, "");
    host = host.replace(/^\[/, "").replace(/\]$/, "");
  } catch {
    return false;
  }
  if (!host) return false;
  if (host === "localhost" || host.endsWith(".localhost")) return true;
  const ipv4 = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/.exec(host);
  if (ipv4) {
    const octets = ipv4.slice(1).map(Number);
    if (octets.some((part) => !Number.isFinite(part) || part > 255)) return false;
    const [first, second] = octets;
    if (first === undefined || second === undefined) return false;
    return (
      first === 10 ||
      first === 127 ||
      (first === 169 && second === 254) ||
      (first === 172 && second >= 16 && second <= 31) ||
      (first === 192 && second === 168) ||
      (first === 100 && second >= 64 && second <= 127)
    );
  }
  if (host.includes(":")) {
    if (host === "::1") return true;
    if (host.startsWith("fc") || host.startsWith("fd")) return true;
    if (
      host.startsWith("fe8") ||
      host.startsWith("fe9") ||
      host.startsWith("fea") ||
      host.startsWith("feb")
    ) {
      return true;
    }
  }
  if (!host.includes(".")) return true;
  return [
    ".local",
    ".lan",
    ".internal",
    ".localdomain",
    ".home.arpa",
    ".home",
    ".intranet",
    ".plex.direct",
  ].some((suffix) => host.endsWith(suffix));
}

export function formatLastSeen(seconds: number | null): string {
  if (!seconds) return "Not seen yet";
  const now = Math.floor(Date.now() / 1000);
  const delta = Math.max(0, now - seconds);
  if (delta < 60) return "Just now";
  if (delta < 3600) {
    const minutes = Math.floor(delta / 60);
    return `${minutes} ${minutes === 1 ? "minute" : "minutes"} ago`;
  }
  if (delta < 86_400) {
    const hours = Math.floor(delta / 3600);
    return `${hours} ${hours === 1 ? "hour" : "hours"} ago`;
  }
  if (delta < 172_800) return "Yesterday";
  return new Date(seconds * 1000).toLocaleDateString(undefined, {
    month: "short",
    day: "numeric",
    year: "numeric",
  });
}

export function serverStatus(server: MediaServerSummary | undefined): string {
  if (!server) return "Setup needed";
  return server.tokenPresent ? "Connected" : "Setup needed";
}

export function runtimeLabel(seconds: number | null): string {
  if (!seconds || seconds <= 0) return "";
  const minutes = Math.max(1, Math.round(seconds / 60));
  if (minutes < 60) return `${minutes} min`;
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  return rest === 0 ? `${hours} hr` : `${hours} hr ${rest} min`;
}
