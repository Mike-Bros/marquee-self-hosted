-- Marquee schema v1. Applied once, never edited.
-- All external ids are TEXT. Internal join keys are INTEGER.

CREATE TABLE app_meta (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
) STRICT;

CREATE TABLE settings (
  key TEXT PRIMARY KEY,
  value_json TEXT NOT NULL,
  updated_at INTEGER NOT NULL
) STRICT;

CREATE TABLE titles (
  id INTEGER PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('movie', 'series', 'anime')),
  title TEXT NOT NULL,
  original_title TEXT,
  sort_title TEXT NOT NULL,
  year INTEGER,
  end_year INTEGER,
  overview TEXT,
  tagline TEXT,
  runtime_min INTEGER,
  status TEXT,
  original_language TEXT,
  content_rating TEXT,
  poster_path TEXT,
  backdrop_path TEXT,
  logo_path TEXT,
  blurhash TEXT,
  dominant_color TEXT,
  vote_average REAL,
  vote_count INTEGER,
  popularity REAL,
  adult INTEGER NOT NULL DEFAULT 0 CHECK (adult IN (0, 1)),
  metadata_json TEXT,
  fetched_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
) STRICT;

CREATE INDEX idx_titles_search ON titles(sort_title);
CREATE INDEX idx_titles_kind_year ON titles(kind, year DESC);
CREATE INDEX idx_titles_popularity ON titles(popularity DESC);
CREATE INDEX idx_titles_updated ON titles(updated_at DESC);

CREATE TABLE external_ids (
  id INTEGER PRIMARY KEY,
  title_id INTEGER NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
  source TEXT NOT NULL CHECK (source IN ('tmdb', 'imdb', 'tvdb', 'anilist', 'mal', 'trakt', 'wikidata')),
  external_id TEXT NOT NULL,
  kind TEXT NOT NULL DEFAULT '',
  is_primary INTEGER NOT NULL DEFAULT 0 CHECK (is_primary IN (0, 1)),
  confidence REAL NOT NULL DEFAULT 1.0,
  season_offset INTEGER NOT NULL DEFAULT 0,
  episode_offset INTEGER NOT NULL DEFAULT 0,
  updated_at INTEGER NOT NULL,
  UNIQUE (source, external_id, kind)
) STRICT;

CREATE INDEX idx_external_ids_title ON external_ids(title_id);
CREATE INDEX idx_external_ids_source ON external_ids(source, is_primary);

CREATE TABLE seasons (
  title_id INTEGER NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
  season_number INTEGER NOT NULL,
  name TEXT,
  overview TEXT,
  poster_path TEXT,
  air_date TEXT,
  episode_count INTEGER,
  PRIMARY KEY (title_id, season_number)
) STRICT;

CREATE TABLE episodes (
  id INTEGER PRIMARY KEY,
  title_id INTEGER NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
  season_number INTEGER NOT NULL,
  episode_number INTEGER NOT NULL,
  name TEXT,
  overview TEXT,
  still_path TEXT,
  air_date TEXT,
  runtime_min INTEGER,
  absolute_number INTEGER,
  special INTEGER NOT NULL DEFAULT 0 CHECK (special IN (0, 1)),
  updated_at INTEGER NOT NULL,
  UNIQUE (title_id, season_number, episode_number)
) STRICT;

CREATE INDEX idx_episodes_title ON episodes(title_id, season_number, episode_number);
CREATE INDEX idx_episodes_air ON episodes(air_date);

CREATE TABLE providers (
  id INTEGER PRIMARY KEY,
  slug TEXT NOT NULL UNIQUE,
  name TEXT NOT NULL,
  tmdb_provider_id INTEGER UNIQUE,
  kind TEXT NOT NULL CHECK (kind IN ('subscription', 'free', 'library', 'personal', 'public')),
  logo_path TEXT,
  homepage TEXT,
  deep_link_template TEXT,
  deep_link_kind TEXT CHECK (deep_link_kind IN ('search', 'title', 'none')),
  display_priority INTEGER NOT NULL DEFAULT 100,
  updated_at INTEGER NOT NULL
) STRICT;

CREATE INDEX idx_providers_priority ON providers(display_priority);

CREATE TABLE offers (
  id INTEGER PRIMARY KEY,
  title_id INTEGER NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
  episode_id INTEGER REFERENCES episodes(id) ON DELETE CASCADE,
  region TEXT NOT NULL,
  provider_id INTEGER NOT NULL REFERENCES providers(id) ON DELETE CASCADE,
  monetization TEXT NOT NULL CHECK (monetization IN ('flatrate', 'free', 'ads', 'rent', 'buy', 'addon')),
  quality TEXT,
  price_cents INTEGER NOT NULL DEFAULT -1,
  currency TEXT,
  deep_link TEXT,
  source TEXT NOT NULL CHECK (source IN ('tmdb', 'watchmode', 'streaming-availability', 'extension', 'manual')),
  confidence REAL NOT NULL DEFAULT 1.0,
  observed_at INTEGER NOT NULL,
  expires_at INTEGER,
  fingerprint TEXT NOT NULL UNIQUE
) STRICT;

CREATE UNIQUE INDEX idx_offers_unique
  ON offers(title_id, region, COALESCE(episode_id, 0), provider_id, monetization, COALESCE(quality, ''), price_cents);
CREATE INDEX idx_offers_title_region ON offers(title_id, region);
CREATE INDEX idx_offers_expiry ON offers(expires_at) WHERE expires_at IS NOT NULL;
CREATE INDEX idx_offers_provider ON offers(provider_id, region);

CREATE TABLE sources (
  id TEXT PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('metadata', 'availability', 'tracking', 'library')),
  name TEXT NOT NULL,
  enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
  updated_at INTEGER NOT NULL
) STRICT;

CREATE TABLE library (
  title_id INTEGER PRIMARY KEY REFERENCES titles(id) ON DELETE CASCADE,
  status TEXT NOT NULL CHECK (status IN ('planned', 'watching', 'paused', 'completed', 'dropped')),
  rating REAL CHECK (rating IS NULL OR (rating >= 0 AND rating <= 10)),
  favorite INTEGER NOT NULL DEFAULT 0 CHECK (favorite IN (0, 1)),
  notes TEXT,
  added_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  last_activity_at INTEGER
) STRICT;

CREATE INDEX idx_library_status ON library(status, updated_at DESC);
CREATE INDEX idx_library_updated ON library(updated_at DESC);

CREATE TABLE playback_state (
  title_id INTEGER NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
  episode_id INTEGER NOT NULL DEFAULT 0,
  position_sec INTEGER NOT NULL DEFAULT 0 CHECK (position_sec >= 0),
  duration_sec INTEGER NOT NULL DEFAULT 0 CHECK (duration_sec >= 0),
  completed INTEGER NOT NULL DEFAULT 0 CHECK (completed IN (0, 1)),
  origin TEXT NOT NULL CHECK (origin IN ('player', 'manual', 'smtc', 'trakt', 'anilist', 'jellyfin', 'plex', 'import')),
  updated_at INTEGER NOT NULL,
  PRIMARY KEY (title_id, episode_id)
) STRICT;

CREATE INDEX idx_playback_updated ON playback_state(updated_at DESC);

CREATE TABLE history (
  id INTEGER PRIMARY KEY,
  title_id INTEGER NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
  episode_id INTEGER NOT NULL DEFAULT 0,
  watched_at INTEGER NOT NULL,
  position_sec INTEGER NOT NULL DEFAULT 0,
  duration_sec INTEGER NOT NULL DEFAULT 0,
  completed INTEGER NOT NULL DEFAULT 0 CHECK (completed IN (0, 1)),
  origin TEXT NOT NULL,
  source_id TEXT,
  deleted_at INTEGER
) STRICT;

CREATE INDEX idx_history_watched ON history(watched_at DESC);
CREATE INDEX idx_history_title ON history(title_id, watched_at DESC);

CREATE TABLE api_cache (
  key TEXT PRIMARY KEY,
  kind TEXT NOT NULL,
  body TEXT NOT NULL,
  etag TEXT,
  last_modified TEXT,
  status INTEGER,
  fetched_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL
) STRICT;

CREATE INDEX idx_api_cache_expires ON api_cache(kind, expires_at);
