const BASE = "https://image.tmdb.org/t/p";

export type TmdbSize = "w300" | "w342" | "w500" | "w780" | "w1280";

export function tmdb(size: TmdbSize, path: string): string {
  if (!path) return "";
  // Built-in public-domain artwork is stored as an absolute https URL.
  if (/^https?:\/\//i.test(path)) return path;
  // Media-server artwork is a same-origin path served by this app's proxy.
  if (path.startsWith("/media/")) return path;
  return `${BASE}/${size}${path.startsWith("/") ? path : `/${path}`}`;
}

export function posterUrl(path: string): string {
  return tmdb("w342", path);
}

export function detailPosterUrl(path: string): string {
  return tmdb("w500", path);
}

export function thumbUrl(path: string): string {
  return tmdb("w780", path);
}

export function backdropUrl(path: string): string {
  return tmdb("w1280", path);
}

export function logoUrl(path: string): string {
  return tmdb("w500", path);
}

export function providerLogoUrl(path: string): string {
  return tmdb("w500", path);
}
