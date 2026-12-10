# Command coverage batch two: browse, providers and calendar

Marquee Self-Hosted is a separate self-hosted multi-user product for a homelab. It is not a refactor of the Marquee desktop app. This document records slice 15: the browse, provider list and calendar commands used by the frontend Movies and Shows pages, its provider filters and its calendar page, implemented in `src-tauri/src/server/dispatch.rs` against the copied core.

Code folder: `REPO_PLACEHOLDER`

## Commands implemented

The command names and payload shapes come from `src/lib/api.ts` and the Rust DTOs in `src-tauri/src/domain.rs`. No name was invented.

| Command | Request args | Response |
| --- | --- | --- |
| `catalog_browse` | `{ "input": { "kind": "movie" \| "series" \| "anime", "region"?: string, "language"?: string, "service"?: string \| null, "genre"?: number \| null, "year"?: number \| null, "sort"?: "popular" \| "rating" \| "recent" \| "title", "page"?: number, "perPage"?: number } }` | `BrowsePage`: `items` of `TitleSummary`, `page`, `totalPages`, `totalResults`, `hasNext`, `perPage`, `kind`, `region`, `source`, `stale`, `demo` |
| `providers_list` | `{}` | `ProviderDto[]`: `id`, `tmdbProviderId`, `name`, `slug`, `logoPath`, `displayPriority`, `kind`, `local`, `enabled` |
| `calendar` | `{ "input": { "from"?: string, "to"?: string, "days"?: number, "timezoneOffsetMinutes"?: number, "region"?: string } }` | `CalendarPayload`: `entries` of `CalendarEntryDto` (`id`, `title` of `TitleSummary`, `season`, `episode`, `name`, `overview`, `stillPath`, `airDate`, `airsAt`, `kind`, `beyondWindow`), `windowStart`, `windowEnd`, `fromDate`, `toDate`, `region`, `timezoneOffset`, `source`, `stale`, `demo` |

Arguments are read from `args.input` only. A missing `input` is a `VALIDATION` error (`The input argument is required.`), never a silent default. Inside a present `calendar` input the fields are optional and keep the copied core defaults: a 7 day window, a timezone offset of 0 minutes and the caller's stored region. `catalog_browse` requires `kind`; an empty or unknown kind is a `VALIDATION` error. A title or tenant id in the request body is never used to pick a tenant.

`providers_list` has no input, matching `providersList()` in `api.ts`.

## Behaviour, kept from the desktop commands

- `catalog_browse` checks the TMDB key, loads the caller's settings, validates the browse request against them, resolves the optional service filter to a TMDB provider id, fetches one discover page, stores the titles, and returns the summaries. Region and language come from the input when set, otherwise from the caller's settings. Page is bounded to 1 through 500 and page size to 6 through 20. `kind` `anime` forces genre 16 and origin country JP. An unknown service is a `VALIDATION` error, and a local source such as a media server cannot filter TMDB discovery.
- `providers_list` reads the caller's settings for subscribed providers and returns the global provider registry ordered by display priority and name, with `enabled` set from that caller's subscriptions only.
- `calendar` checks the TMDB key, loads the caller's settings, validates the region, builds the inclusive local date window, reads up to 40 series from the caller's library, fetches next and last air dates for each from TMDB, then builds entries. A failed air date fetch is logged and marks the payload `stale`. If every fetch failed, the first error is returned. With no library series it returns an empty window payload.
- Without a configured TMDB key, `catalog_browse` and `calendar` answer `NO_TMDB_KEY`; `providers_list` needs no key. A `NOT_IMPLEMENTED` answer is never converted to demo data, and no command returns demo data here.

## Core functions reused

Command glue is new. Metadata logic is the copied core:

- Browse: `browse::validate_browse`, `browse::resolve_provider`, `TmdbService::discover_filtered`, `db::catalog::upsert_title`, `db::scoped::title_summaries`.
- Providers: `db::scoped::settings_get`, `db::catalog::providers_list`.
- Calendar: `calendar::build_window`, `calendar::build_entries`, `db::settings::validate_region`, `TmdbService::air_dates`, `db::scoped::title_summaries`, `db::scoped::library_series_refs`.

To keep user state out of the copied global helpers, one split was made without changing desktop behaviour:

- `db::catalog::library_series_refs` now delegates to the new `db::catalog::library_series_refs_for_tenant(conn, tenant_id: Option<i64>, limit)`. With `None` the query is the desktop query (all library rows). `db::scoped::library_series_refs` passes `Some(scope.tenant_id)`, so the tenant is bound in the same statement.

The desktop browse and calendar commands read summaries with `catalog::load_summaries`. The server uses `db::scoped::title_summaries` instead, so each caller sees only their own library flag and progress.

## What stays global, what is user scoped

Global shared metadata, as decided: `titles`, `external_ids`, `seasons`, `episodes`, `providers`, `offers`, `sources`, `api_cache` and `anime_entry_map`. The provider registry and the TMDB title metadata stay global. The TMDB credential and the front proxy proof secret are service configuration, not user identity.

User scoped, read and written only through `db::scoped` with the resolved tenant bound in the same statement: `settings` (region, language, subscribed providers), `library`, `playback_state` and `history`. The provider `enabled` flag, the browse summaries' library and progress state and the calendar's series list all come from the caller's own tenant. Cross-tenant rows answer as absent, never as another user's data.

The identity is still the verified `Remote-User` subject, resolved once per request. A blank subject is refused by the front proxy, and the reserved maintenance subject is refused by `db::scoped`.

## Tests

New and updated tests in `src-tauri/src/server/mod.rs`:

- `catalogue_commands_refuse_a_missing_or_reserved_subject`: now covers `catalog_browse`, `calendar` and `providers_list` too. Each answers 401 for a blank subject and for `maintenance:local`.
- `catalog_browse_requires_an_input`.
- `catalog_browse_without_a_tmdb_key_answers_no_tmdb_key`.
- `catalog_browse_rejects_an_unknown_kind_before_any_tmdb_call`.
- `catalog_browse_rejects_an_unknown_service_before_any_tmdb_call`.
- `providers_list_returns_the_registry_with_the_callers_subscriptions`: Alice subscribes to Netflix and sees it enabled; Bob sees the same registry with it disabled.
- `calendar_requires_an_input`.
- `calendar_without_a_tmdb_key_answers_no_tmdb_key`.
- `calendar_with_no_library_series_returns_an_empty_window`: with an in-memory stand-in key and no library rows, the payload has an empty entry list, the requested dates, source `TMDB` and `demo: false`, with no network call.
- `unimplemented_command_returns_not_implemented`: renamed from `unknown_command_returns_not_implemented` and now uses `player_source`, which remains unimplemented.

New test in `src-tauri/src/db/scoped.rs`, using a seeded series:

- `calendar_series_refs_are_scoped_per_tenant`: Alice's library series is returned for Alice and not for Bob.

The stand-in TMDB key used by two tests is an obviously fake in-memory string, set only on the test service. It is never written anywhere and never sent because those tests stop at validation or at the empty library.

## Verification actually run

Run from `REPO_PLACEHOLDER\src-tauri` in this session on 2026-12-10, after the last code change:

```
cargo test
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
```

Results:

- `cargo test`: exit code 0. 536 tests run: 534 passed, 0 failed, 2 ignored (the two pre-existing live-service smoke tests that need environment credentials). Binary tests 0, doc tests 0.
- `cargo fmt --all -- --check`: exit code 0.
- `cargo clippy --all-targets -- -D warnings`: exit code 0.

Not verified in this session: the live TMDB-backed paths of browse and calendar. No real TMDB key is configured in this session, so only the key-missing, validation, empty-window and subject-refusal paths were exercised against the router. The scoped calendar series list was exercised against a seeded in-memory database. A browser click-through against a running server with a configured key was not run.

## What remains NOT_IMPLEMENTED

`library_upsert`, `library_remove`, `progress_set`, `history_clear`, `player_source` (including the built-in public-domain playback entry), `media_playback_plan`, `media_transcode_stop`, `media_progress_set`, `offer_open`, the media server management commands, the extension commands, the Stremio addon commands, the TMDB key commands, the image cache commands, the native player commands and the updater commands. Each returns the structured `NOT_IMPLEMENTED` error with HTTP 501.

## Boundaries kept

- No frontend source change, no media proxy route change, no container change, no mTLS, no OIDC, no release, no tag and no `marquee-releases` change.
- No file in the desktop repository was changed.
- No push was made.
- No secret value, credential or personal server URL is in this document.
- No em dash and no emoji were added.
