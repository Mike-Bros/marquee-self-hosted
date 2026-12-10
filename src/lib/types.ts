export type MediaKind = "film" | "series" | "anime";

export type ProviderId =
  | "netflix"
  | "prime-video"
  | "disney-plus"
  | "max"
  | "hulu"
  | "paramount-plus"
  | "apple-tv-plus"
  | "peacock"
  | "crunchyroll"
  | "jellyfin"
  | "plex";

export type ServiceState = "subscribed" | "local" | "none";

export type AvailabilityType = "stream" | "rent" | "buy" | "local";

export interface Provider {
  id: ProviderId;
  name: string;
  shortName: string;
  logo: string;
  local: boolean;
  brandColor: string;
}

export interface Availability {
  providerId: ProviderId;
  type: AvailabilityType;
}

export interface Title {
  id: string;
  tmdbId: number;
  kind: MediaKind;
  title: string;
  year: number;
  endYear?: number;
  certification: string;
  runtimeMin?: number;
  seasonCount?: number;
  episodeCount?: number;
  avgEpisodeMin?: number;
  status: string;
  network: string;
  creators: string[];
  cast: string[];
  genres: string[];
  synopsis: string;
  score: number;
  votes: number;
  posterPath: string;
  backdropPath: string;
  logoPath?: string;
  accent: string;
  providers: ProviderId[];
  availability: Availability[];
}

export interface PlaybackProgress {
  positionMin: number;
  totalMin: number;
}

export interface ResumeSeed {
  titleId: string;
  providerId: ProviderId;
  positionMin: number;
  totalMin: number;
  season?: number;
  episode?: number;
}

export interface Episode {
  id?: string;
  titleId: string;
  season: number;
  number: number;
  title: string;
  airDate?: string;
  runtimeMin?: number;
  stillPath?: string;
  watched?: boolean;
}

export interface UpNextSeed {
  id: string;
  titleId: string;
  providerId: ProviderId;
  season: number;
  number: number;
  episodeTitle: string;
  airDate: string;
  flag: "next" | "new" | null;
  stillPath: string;
}

export interface HistoryEntry {
  id: string;
  titleId: string;
  detail: string;
  when: string;
  kind: "started" | "watched" | "finished";
}

export interface SearchAction {
  id: string;
  label: string;
  hint: string;
  path: string;
  keywords: string;
}
