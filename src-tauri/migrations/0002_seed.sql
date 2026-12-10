-- Curated provider registry. TMDB ids are the join keys; local servers use
-- negative ids so they never collide with a TMDB provider.
INSERT OR IGNORE INTO providers
  (id, slug, name, tmdb_provider_id, kind, logo_path, homepage, deep_link_template, deep_link_kind, display_priority, updated_at)
VALUES
  (-1, 'jellyfin', 'Jellyfin', NULL, 'personal', NULL, NULL, NULL, NULL, 90, strftime('%s', 'now')),
  (-2, 'plex', 'Plex', NULL, 'personal', NULL, NULL, NULL, NULL, 91, strftime('%s', 'now')),
  (8, 'netflix', 'Netflix', 8, 'subscription', '/wwemzKWzjKYJFfCeiB57q3r4Bcm.png', NULL, NULL, NULL, 1, strftime('%s', 'now')),
  (9, 'prime-video', 'Prime Video', 9, 'subscription', '/ifhbNuuVnlwYy5oXA5VIb2YR8AZ.png', NULL, NULL, NULL, 2, strftime('%s', 'now')),
  (15, 'hulu', 'Hulu', 15, 'subscription', '/pqUTCleNUiTLAVlelGxUgWn1ELh.png', NULL, NULL, NULL, 3, strftime('%s', 'now')),
  (283, 'crunchyroll', 'Crunchyroll', 283, 'subscription', '/qqyXcZlJQKlRmAD1TCKV7mGLQlt.png', NULL, NULL, NULL, 4, strftime('%s', 'now')),
  (337, 'disney-plus', 'Disney+', 337, 'subscription', '/1edZOYAfoyZyZ3rklNSiUpXX30Q.png', NULL, NULL, NULL, 5, strftime('%s', 'now')),
  (350, 'apple-tv-plus', 'Apple TV+', 350, 'subscription', '/4KAy34EHvRM25Ih8wb82AuGU7zJ.png', NULL, NULL, NULL, 6, strftime('%s', 'now')),
  (386, 'peacock', 'Peacock', 386, 'subscription', '/gIAcGTjKKr0KOHL5s4O36roJ8p7.png', NULL, NULL, NULL, 7, strftime('%s', 'now')),
  (531, 'paramount-plus', 'Paramount+', 531, 'subscription', '/fi83B1oztoS47xxcemFdPMhIzK.png', NULL, NULL, NULL, 8, strftime('%s', 'now')),
  (1899, 'max', 'Max', 1899, 'subscription', '/nmU0UMDJB3dRRQSTUqawzF2Od1a.png', NULL, NULL, NULL, 9, strftime('%s', 'now'));

INSERT OR IGNORE INTO sources (id, kind, name, enabled, updated_at)
VALUES ('tmdb', 'metadata', 'TMDB', 1, strftime('%s', 'now'));
