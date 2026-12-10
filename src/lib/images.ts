import { convertFileSrc } from "@tauri-apps/api/core";

import { hasBackend, invokeCommand, isTauri } from "./ipc";

const TMDB_IMAGE_PREFIX = "https://image.tmdb.org/t/p/";

export interface ImageCacheResolution {
  path: string;
  bytes: number;
  cached: boolean;
}

export interface ImageCacheStats {
  entryCount: number;
  bytesUsed: number;
  byteLimit: number;
  oldestEntryAt: number | null;
}

const resolved = new Map<string, string>();
const inFlight = new Map<string, Promise<string>>();

/**
 * Turn a cached image path into a URL the current shell can load. Desktop
 * paths go through the Tauri file protocol. In web mode only HTTP(S) URLs
 * and same-origin paths are usable; a local filesystem path has no web
 * route yet, so the caller falls back to the original TMDB URL instead of
 * requesting a file path over HTTP.
 */
function webUsablePath(path: string, source: string): string {
  if (
    path.startsWith("https://") ||
    path.startsWith("http://") ||
    path.startsWith("/")
  ) {
    try {
      const parsed = new URL(path, window.location.origin);
      const host = parsed.hostname.toLowerCase();
      if (
        parsed.origin === window.location.origin ||
        host === "127.0.0.1" ||
        host === "localhost" ||
        host === "::1"
      ) {
        return `${window.location.origin}${parsed.pathname}${parsed.search}${parsed.hash}`;
      }
      return path;
    } catch {
      return path;
    }
  }
  return source;
}

/**
 * Resolve a TMDB image through the disk cache.
 *
 * Built-in artwork and Jellyfin proxy URLs pass through untouched. A cache
 * failure also falls back to the original URL so a broken cache never
 * becomes a broken image. In web mode the resolve command goes to the
 * server over HTTP; when the server has no usable cache route yet, the
 * original TMDB URL is used and no demo data is substituted.
 */
export function resolveImageUrl(source: string, width?: number): Promise<string> {
  if (!source || !hasBackend() || !source.startsWith(TMDB_IMAGE_PREFIX)) {
    return Promise.resolve(source);
  }

  const key = `${width ?? 0}|${source}`;
  const cached = resolved.get(key);
  if (cached) return Promise.resolve(cached);

  const pending = inFlight.get(key);
  if (pending) return pending;

  const request = invokeCommand<ImageCacheResolution>("image_cache_resolve", {
    source,
    width: width ?? null,
  })
    .then((result) => {
      const url = isTauri()
        ? convertFileSrc(result.path)
        : webUsablePath(result.path, source);
      resolved.set(key, url);
      return url;
    })
    .catch(() => source)
    .finally(() => {
      inFlight.delete(key);
    });

  inFlight.set(key, request);
  return request;
}

export async function imageCacheStats(): Promise<ImageCacheStats> {
  if (!hasBackend()) {
    return {
      entryCount: 0,
      bytesUsed: 0,
      byteLimit: 512 * 1024 * 1024,
      oldestEntryAt: null,
    };
  }
  return invokeCommand<ImageCacheStats>("image_cache_stats", {});
}
