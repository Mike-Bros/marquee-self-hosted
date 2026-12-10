-- AniList entry map for anime titles. One row per AniList entry that covers
-- part of the local flat episode list, in chain order. The rows are a cache
-- built from public AniList data and validated against the local season
-- counts; they never replace the local rows as the source of truth.

CREATE TABLE anime_entry_map (
  title_id INTEGER NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
  entry_order INTEGER NOT NULL,
  anilist_id INTEGER NOT NULL,
  flat_start INTEGER NOT NULL,
  flat_end INTEGER NOT NULL,
  title_english TEXT,
  title_romaji TEXT,
  title_native TEXT,
  synonyms_json TEXT NOT NULL DEFAULT '[]',
  episodes INTEGER,
  season_year INTEGER,
  updated_at INTEGER NOT NULL,
  PRIMARY KEY (title_id, entry_order)
) STRICT;

CREATE INDEX idx_anime_entry_map_anilist ON anime_entry_map(anilist_id);
