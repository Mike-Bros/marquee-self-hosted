import type { MediaKind } from "./types";

export type BrowseScope = "movie" | "series" | "anime";
export type BrowseSort = "popular" | "rating" | "recent" | "title";

export interface GenreOption {
  id: number;
  label: string;
}

export interface SortOption {
  id: BrowseSort;
  label: string;
}

export const BROWSE_SORTS: SortOption[] = [
  { id: "popular", label: "Popular" },
  { id: "rating", label: "Rating" },
  { id: "recent", label: "Recent" },
  { id: "title", label: "Title A to Z" },
];

export const BROWSE_REGIONS: { id: string; label: string }[] = [
  { id: "US", label: "United States" },
  { id: "GB", label: "United Kingdom" },
  { id: "CA", label: "Canada" },
  { id: "DE", label: "Germany" },
  { id: "FR", label: "France" },
  { id: "JP", label: "Japan" },
  { id: "AU", label: "Australia" },
];

const MOVIE_GENRES: GenreOption[] = [
  { id: 28, label: "Action" },
  { id: 12, label: "Adventure" },
  { id: 16, label: "Animation" },
  { id: 35, label: "Comedy" },
  { id: 80, label: "Crime" },
  { id: 99, label: "Documentary" },
  { id: 18, label: "Drama" },
  { id: 10751, label: "Family" },
  { id: 14, label: "Fantasy" },
  { id: 27, label: "Horror" },
  { id: 9648, label: "Mystery" },
  { id: 10749, label: "Romance" },
  { id: 878, label: "Science Fiction" },
  { id: 53, label: "Thriller" },
  { id: 37, label: "Western" },
];

const SERIES_GENRES: GenreOption[] = [
  { id: 10759, label: "Action & Adventure" },
  { id: 16, label: "Animation" },
  { id: 35, label: "Comedy" },
  { id: 80, label: "Crime" },
  { id: 99, label: "Documentary" },
  { id: 18, label: "Drama" },
  { id: 10751, label: "Family" },
  { id: 10762, label: "Kids" },
  { id: 9648, label: "Mystery" },
  { id: 10764, label: "Reality" },
  { id: 10765, label: "Sci-Fi & Fantasy" },
  { id: 10766, label: "Soap" },
  { id: 10767, label: "Talk" },
  { id: 10768, label: "War & Politics" },
  { id: 37, label: "Western" },
];

const ANIME_GENRES: GenreOption[] = [
  { id: 16, label: "Animation" },
  { id: 10759, label: "Action & Adventure" },
  { id: 35, label: "Comedy" },
  { id: 18, label: "Drama" },
  { id: 14, label: "Fantasy" },
  { id: 10765, label: "Sci-Fi & Fantasy" },
  { id: 10749, label: "Romance" },
];

export function genresFor(scope: BrowseScope): GenreOption[] {
  switch (scope) {
    case "movie":
      return MOVIE_GENRES;
    case "series":
      return SERIES_GENRES;
    case "anime":
      return ANIME_GENRES;
  }
}

export function genreLabel(scope: BrowseScope, id: number): string | undefined {
  return genresFor(scope).find((genre) => genre.id === id)?.label;
}

export function kindForScope(scope: BrowseScope): MediaKind {
  return scope === "movie" ? "film" : scope;
}

export function scopeForKind(kind: MediaKind): BrowseScope {
  return kind === "film" ? "movie" : kind;
}

export function browseYears(count = 36): number[] {
  const current = new Date().getFullYear();
  return Array.from({ length: count }, (_, index) => current - index);
}
