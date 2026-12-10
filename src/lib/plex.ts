import type { MediaItem } from "./api";

const PLEX_PREFIX = "plex:";

export function plexBoundaryId(serverId: string, itemId: string): string {
  return `${PLEX_PREFIX}${serverId}:${itemId}`;
}

export function isPlexItemId(value: string): boolean {
  return value.startsWith(PLEX_PREFIX);
}

/** Parse `plex:<serverId>:<ratingKey>` without treating the rating key as a number. */
export function parsePlexItemId(
  value: string,
): { serverId: string; itemId: string } | null {
  if (!isPlexItemId(value)) return null;
  const rest = value.slice(PLEX_PREFIX.length);
  const split = rest.indexOf(":");
  if (split <= 0 || split >= rest.length - 1) return null;
  return {
    serverId: rest.slice(0, split),
    itemId: rest.slice(split + 1),
  };
}

export function plexItemPath(serverId: string, itemId: string): string {
  return `#/plex/${encodeURIComponent(serverId)}/${encodeURIComponent(itemId)}`;
}

/** The Plex web item page. The Plex token is added by the browser, never here. */
export function plexWebItemUrl(
  baseUrl: string,
  machineId: string,
  itemId: string,
): string {
  const base = baseUrl.replace(/\/+$/, "");
  const key = encodeURIComponent(`/library/metadata/${itemId}`);
  return `${base}/web/index.html#!/server/${encodeURIComponent(machineId)}/details?key=${key}`;
}

export function plexItemHref(item: MediaItem): string {
  return plexItemPath(item.serverId, item.itemId);
}
