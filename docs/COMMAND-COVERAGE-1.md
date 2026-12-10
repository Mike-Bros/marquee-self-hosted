# Command coverage batch one: catalogue reads

Marquee Self-Hosted is a separate self-hosted multi-user product for a homelab. It is not a refactor of the Marquee desktop app. This document records slice 11: the catalogue read commands used by the frontend home, search, title detail and season detail pages, implemented in `src-tauri/src/server/dispatch.rs` against the copied core.

Code folder: `REPO_PLACEHOLDER`

## Commands implemented

The command names and payload shapes come from `src/lib/api.ts` and the Rust DTOs in `src-tauri/src/domain.rs`. No name was invented.

| Command | Request args | Response |
| --- | --- | --- |
| `catalog_home` | `{}` | `HomePayload`: `sections` (`Section`: `id`, `title`, `kind`, `items` of `TitleSummary`, `stale`), `region`, `generatedAt`, `stale`, `demo` |
| `catalog_search` | `{ "input": { "query": string, "page"?: number, "kind"?: "movie" \| "series" \| "anime" } }` | `SearchPage`: `query`, `page`, `totalPages`, `totalResults`, `items` of `TitleSummary`, `localOnly`, `stale`, `demo` |
| `title_detail` | `{ "input": { "id": string } }` | `TitleDetail`: the `TitleSummary` fields flattened, plus `originalTitle`, `tagline`, `seasons`, `credits`, `videos`, `externalIds`, `offers`, `recommendations`, `library`, `nextUp`, `stale`, `lastCheckedAt`, `demo` |
| `season_detail` | `{ "input": { "titleId": string, "season": number } }` | `SeasonDetailDto`: `titleId`, `seasonNumber`, `name`, `overview`, `posterPath`, `airDate`, `episodes` (`EpisodeDto`: `id`, `titleId`, `season`, `number`, `name`, `overview`, `stillPath`, `airDate`, `runtimeMin`, `special`, `watched`, `progress`), `stale` |

Arguments are read from `args.input` only. A missing input is a `VALIDATION` error (`The input argument is required.`), never a silent default. A title or tenant id in the request body is never used to pick a tenant.

`catalog_home` has no input, matching `catalogHome()` in `api.ts`.

## Behaviour, kept from the desktop commands

- `catalog_home` fetches trending today, trending this week (sorted by score, first 20), popular movies and popular series from TMDB in parallel, stores the titles, then returns the non-empty sections. A section error is logged and the rest are returned with `stale: true`. If every section fails, the first error is returned.
- `catalog_search` trims the query, bounds the page to 1 through 500, returns an empty page for an empty query without a TMDB call, refuses a query over 200 characters, merges local matches with TMDB results, de-duplicates, ranks, and truncates to 40. If TMDB fails but local matches exist, it returns the local matches with `localOnly: true` and `stale: true`.
- `title_detail` accepts a `tmdb:movie:<id>`, `tmdb:tv:<id>` or stored boundary id, refreshes the detail from TMDB, stores it, and returns the stored detail. If the refresh fails and a stored title exists, it serves the stored detail with `stale: true` instead of an error.
- `season_detail` refuses a negative season, resolves the title, requires a TMDB record of kind `tv`, refreshes the season from TMDB, stores it, and returns the stored season. If the refresh fails and the season is stored, it serves the stored season with `stale: true`.
- Without a configured TMDB key each command answers `NO_TMDB_KEY`, which the frontend turns into its labelled demo catalogue. A `NOT_IMPLEMENTED` answer is never converted to demo data.

## Core functions reused

Command glue is new. Metadata logic is the copied core:

- Home: `TmdbService::trending`, `TmdbService::discover`, `db::catalog::upsert_title`, `db::scoped::title_summaries`.
- Search: `db::catalog::search_local_ids`, `TmdbService::search`, `db::catalog::upsert_title`, `db::catalog::rank_search_results`, `db::scoped::title_summaries`.
- Title detail: `db::catalog::find_title_id`, `db::catalog::tmdb_ref_for_title`, `TmdbService::detail`, `db::catalog::upsert_detail`, `db::scoped::title_detail`.
- Season detail: `db::catalog::resolve_title_id`, `db::catalog::tmdb_ref_for_title`, `TmdbService::season`, `db::catalog::upsert_season_detail`, `db::scoped::season_detail`.

To keep shared metadata separate from user state, three copied loaders were split without changing their desktop behaviour:

- `db::catalog::load_summaries` now reads the desktop user state and calls the new `load_summaries_with_user_state`, which takes the library flags and progress map as parameters.
- `db::catalog::load_detail` keeps its desktop behaviour and is built on the new `load_detail_metadata` (no library, progress or next-up state) plus its own user state reads.
- `db::catalog::season_detail` keeps its desktop behaviour and is built on the new `season_detail_metadata` (no episode playback state). `next_episode_after` was extracted from `load_next_up`, and `search_local_ids` from `search_local`.

The scoped module (`src-tauri/src/db/scoped.rs`) then fills the user state for the caller: `title_summaries`, `title_detail` (`library`, `progress`, `nextUp`, recommendation flags) and `season_detail` (`watched`, `progress` per episode). It also now serves the nested title summaries of `library_list`, `continue_list` and `history_list` through the same scoped loader.

## What stays global, what is user scoped

Global shared metadata, as decided: `titles`, `external_ids`, `seasons`, `episodes`, `providers`, `offers`, `sources`, `api_cache` and `anime_entry_map`. The TMDB credential and the front proxy proof secret are service configuration, not user identity. The catalogue upserts write only these shared tables.

User scoped, read and written only through `db::scoped` with the resolved tenant bound in the same statement: `library`, `playback_state`, `history`, and per-user `settings` (region, language, subscribed providers). The detail responses carry no other tenant's library entry, progress, next-up or episode state. Cross-tenant rows answer as absent, never as another user's data.

The identity is still the verified `Remote-User` subject, resolved once per request. A blank subject is refused by the front proxy, and the reserved maintenance subject is refused by `db::scoped`.

## Tests

New tests in `src-tauri/src/server/mod.rs`:

- `catalogue_commands_refuse_a_missing_or_reserved_subject`: all four commands answer 401 for a blank subject and for `maintenance:local`.
- `catalog_home_without_a_tmdb_key_answers_no_tmdb_key`.
- `catalog_search_with_an_empty_query_returns_an_empty_page`.
- `catalog_search_without_a_tmdb_key_answers_no_tmdb_key`.
- `title_detail_requires_an_input`.
- `title_detail_without_a_tmdb_key_answers_no_tmdb_key`.
- `season_detail_rejects_a_negative_season`.
- `season_detail_requires_an_input`.
- `season_detail_without_a_tmdb_key_answers_no_tmdb_key`.

The existing `unknown_command_returns_not_implemented` test now uses `catalog_browse`, which is still unimplemented.

New tests in `src-tauri/src/db/scoped.rs`, using a seeded series:

- `catalogue_summaries_show_only_the_callers_library_and_progress`: Alice's library flag and 30 percent progress appear for Alice and not for Bob.
- `catalogue_detail_keeps_user_state_in_the_callers_tenant`: Alice's library entry, progress and next-up (episode 2 after a completed episode 1) appear for Alice; Bob sees no library entry, no progress and next-up episode 1. Alice's watched episode and progress appear in the season detail; Bob's season has none.

## Verification actually run

Run from `REPO_PLACEHOLDER\src-tauri` in this session on 2026-12-10, after the last code change:

```
cargo test
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
```

Results:

- `cargo test`: exit code 0. 520 tests run: 518 passed, 0 failed, 2 ignored (the two pre-existing live-service smoke tests that need environment credentials). Binary tests 0, doc tests 0.
- `cargo fmt --all -- --check`: exit code 0.
- `cargo clippy --all-targets -- -D warnings`: exit code 0.

Not verified in this session: the live TMDB-backed paths of the four commands. No TMDB key is configured in this session, so only the key-missing, empty-query, input-validation and subject-refusal paths were exercised. The scoped catalogue state was exercised against a seeded in-memory database. A browser click-through against a running server with a configured key was not run.

## What remains NOT_IMPLEMENTED

`catalog_browse`, `calendar`, `providers_list`, `library_upsert`, `library_remove`, `progress_set`, `history_clear`, `player_source`, `media_playback_plan`, `media_transcode_stop`, `media_progress_set`, `offer_open`, the media server management commands, the extension commands, the Stremio addon commands, the TMDB key commands, the image cache commands, the native player commands and the updater commands. Each returns the structured `NOT_IMPLEMENTED` error with HTTP 501.

## Boundaries kept

- No frontend source change, no proxy route work, no container change, no mTLS, no OIDC, no release, no tag and no `marquee-releases` change.
- No file in the desktop repository was changed.
- No push was made.
- No secret value, credential or personal server URL is in this document.
- No em dash and no emoji were added.
