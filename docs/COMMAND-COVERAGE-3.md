# Command coverage batch three: per-user state writes

Marquee Self-Hosted is a separate self-hosted multi-user product for a homelab. It is not a refactor of the Marquee desktop app. This document records slice 16: the four per-user state write commands used by the frontend library, progress and history actions, implemented in `src-tauri/src/server/dispatch.rs` against the copied core in `src-tauri/src/db/scoped.rs`.

Code folder: `REPO_PLACEHOLDER`

## Commands implemented

The command names and payload shapes come from `src/lib/api.ts` and the Rust DTOs in `src-tauri/src/domain.rs`. No name was invented.

| Command | Request args | Response |
| --- | --- | --- |
| `library_upsert` | `{ "input": { "titleId": string, "status": "planned" \| "watching" \| "paused" \| "completed" \| "dropped", "rating"?: number \| null, "favorite"?: boolean \| null, "notes"?: string \| null } }` | `LibraryEntryDto`: `titleId`, `status`, `rating`, `favorite`, `notes`, `addedAt`, `updatedAt`, `lastActivityAt`, `title` (a `TitleSummary`), `progress` (a `ProgressSummary`, when present) |
| `library_remove` | `{ "titleId": string }` | `null` (void) |
| `progress_set` | `{ "input": { "titleId": string, "episodeId"?: string \| null, "positionSec": number, "durationSec": number, "completed"?: boolean \| null } }` | `ProgressSummary`: `episodeId`, `season`, `episode`, `positionSec`, `durationSec`, `percent`, `updatedAt` |
| `history_clear` | `{}` | `HistoryClearResult`: `cleared` (number of history rows cleared for the caller) |

A missing `input` for `library_upsert` and `progress_set` is a `VALIDATION` error (`The input argument is required.`), and a missing, null, non-string or empty `titleId` for `library_remove` is a `VALIDATION` error (`The titleId argument is required.` or `The titleId argument is invalid.`). Neither is ever a silent default. `history_clear` takes no input, matching `historyClear()` in `api.ts`, which sends `{}`.

## The scoped write rule

Every one of these commands writes user state, so every row touched is scoped by the resolved tenant through `db::scoped`, with the tenant bound in the same statement as the write:

- Identity comes only from the verified `Remote-User` subject. Dispatch resolves it once per request with `db::scoped::resolve_or_claim` before any command runs. A tenant id or user id in a request body is never read and never selects the target. The DTOs carry no such fields, and dispatch ignores extra body fields.
- `library_upsert` inserts with `tenant_id` set to the caller's tenant and conflicts on `(tenant_id, title_id)`, so it creates or updates only the caller's own library row.
- `library_remove` deletes with `WHERE tenant_id = ? AND title_id = ?`. If no row is removed for the caller's tenant, the answer is `NOT_FOUND` (HTTP 404), never forbidden.
- `progress_set` inserts into `playback_state` with the caller's `tenant_id` and conflicts on `(tenant_id, title_id, episode_id)`. The history row it writes on completion, the history soft delete when progress is un-completed, and the library `last_activity_at` update all bind the same tenant in the same statement.
- `history_clear` soft deletes with `WHERE tenant_id = ? AND deleted_at IS NULL` and reports the caller's changed row count only.
- A title that is not in the local catalogue answers `NOT_FOUND` and writes nothing, for both `library_upsert` and `progress_set`.
- Cross-tenant behaviour, stated plainly: `library_remove` aimed at another tenant's library row answers `NOT_FOUND` and leaves that row unchanged. `library_upsert` and `progress_set` for a shared global title write the caller's own tenant row and leave the other tenant's row unchanged. `history_clear` by another tenant clears zero rows and leaves the owner's history unchanged; it has no target row, so there is no not-found case for it.

The shared `AppError` envelope and status mapping are kept: `VALIDATION` answers HTTP 400, `NOT_FOUND` answers HTTP 404, `UNAUTHORIZED` answers HTTP 401 and `NOT_IMPLEMENTED` answers HTTP 501.

## Validation, kept from the copied core

Command glue is new. Validation and DTOs are the copied core, reused through the scoped functions rather than invented anew:

- `library_upsert`: the status must be one of the known library statuses (`valid_library_status`), a rating must be between 0 and 10, and notes are limited to 10,000 characters. An unknown status or an out of range rating is a `VALIDATION` error.
- `progress_set`: negative position or duration values are a `VALIDATION` error, and an episode id that does not belong to the title is a `VALIDATION` error. The position is clamped to the duration when the duration is positive. Completion uses the copied `completion_threshold` and `is_complete` rules unless the caller sends `completed` explicitly.
- `library_remove` and `history_clear` need no further field validation beyond the required `titleId` above and the subject checks.

A blank subject and the reserved `maintenance:local` subject are refused before any write, by the front proxy proof middleware and by `db::scoped` respectively.

## Core functions reused

- Writes: `db::scoped::library_upsert`, `db::scoped::library_remove`, `db::scoped::progress_set`, `db::scoped::history_clear`.
- Settings for the upsert response region: `db::scoped::settings_get`.
- Title resolution and summaries: `db::catalog::resolve_title_id`, `db::scoped::title_summaries` and the scoped progress readback inside `db::scoped`.
- DTOs and copied helpers in `domain.rs`: `LibraryUpsertInput`, `LibraryEntryDto`, `ProgressSetInput`, `ProgressSummary`, `HistoryClearResult`, `valid_library_status`, `parse_episode_boundary_id`, `episode_boundary_id`, `completion_threshold`, `is_complete` and `percent`.

The web path never calls the copied desktop write functions in `db::library`. Those stay unreachable from the web server and operate in the reserved maintenance scope, which no request subject can resolve to. The scoped write functions in `db::scoped` mirror the desktop validation and behaviour with the tenant bound into every statement.

## Tests

New tests in `src-tauri/src/server/mod.rs`, each driving the real router with the test front proxy proof:

- `state_write_commands_refuse_a_missing_or_reserved_subject`: all four commands answer 401 for a blank subject and for `maintenance:local`.
- `library_upsert_is_scoped_and_unknown_titles_answer_not_found`: Alice writes a library row (with junk tenant and user ids in the body, which are ignored), reads it back through `library_list`, and Bob writes his own different row for the same title without changing Alice's. An unknown title answers `NOT_FOUND` and writes nothing.
- `library_upsert_requires_an_input_and_valid_values`: a missing input, a null input, a missing status, an unknown status and an out of range rating each answer `VALIDATION`.
- `library_remove_is_scoped_and_cross_tenant_answers_not_found`: Bob removing Alice's row answers `NOT_FOUND` and Alice keeps her row. Missing, empty and non-string `titleId` values answer `VALIDATION`. Alice then removes her own row, and removing it again answers `NOT_FOUND`.
- `progress_set_is_scoped_and_unknown_titles_answer_not_found`: Alice sets progress and reads it back through `continue_list`. Bob sets different progress for the same title without changing Alice's percentage. An unknown title answers `NOT_FOUND`.
- `progress_set_requires_an_input_and_non_negative_values`: a missing input, a null input, missing position and duration, and negative position or duration values each answer `VALIDATION`.
- `history_clear_is_scoped_to_the_caller`: a completed progress write creates one history row for Alice. Bob clears his own empty history (`cleared: 0`) and Alice's history is still there. Alice clears hers (`cleared: 1`), and a second clear reports `cleared: 0`.

The valid write paths use a seeded shared series title in the in-memory test database, in the same shape the scoped tests in `db::scoped` already use. Title metadata stays global; every user row written stays in the caller's tenant.

## Verification actually run

Run from `REPO_PLACEHOLDER\src-tauri` in this session on 2026-12-10, after the last code change:

```
cargo test
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
```

Results:

- `cargo test`: exit code 0. 545 tests run: 543 passed, 0 failed, 2 ignored (the two pre-existing live-service smoke tests that need environment credentials). Binary tests 0, doc tests 0.
- `cargo fmt --all -- --check`: exit code 0.
- `cargo clippy --all-targets -- -D warnings`: exit code 0.

Not verified in this session: a browser click-through against a running server behind a real front proxy with a real TMDB key. The write paths were exercised through the router against an in-memory database with the test proof and test subjects. Media server playback progress (`media_progress_set`) is out of scope here and was not exercised.

## What remains NOT_IMPLEMENTED

The 16 Jellyfin and Plex media server commands are now implemented on the web surface: `media_server_add`, `jellyfin_quick_connect_start`, `jellyfin_quick_connect_poll`, `jellyfin_quick_connect_cancel`, `plex_pin_start`, `plex_pin_complete`, `plex_open_link`, `media_server_test`, `media_server_remove`, `media_server_list`, `media_server_browse`, `media_playback_plan`, `media_transcode_stop`, `media_progress_set`, `media_playback_open` and `media_server_open`. See `docs/MEDIA-SERVER-WEB.md` for the adaptation map, security design, reviewer fixes, gates and residuals.

The nine Stremio addon commands are now implemented on the web surface: `stremio_addon_add`, `stremio_addon_list`, `stremio_addon_remove`, `stremio_addon_toggle`, `stremio_addon_streams`, `stremio_addon_health`, `stremio_addon_open`, `stremio_addon_plan` and `stremio_addon_progress_set`. See `docs/STREMIO-WEB.md` for the adaptation map, secret storage and same-origin design, the reviewer fix, gates and residuals.

Still NOT_IMPLEMENTED: `offer_open`, the extension commands listed as still 501 below, the image cache commands, the native player commands and the updater commands. Each returns the structured `NOT_IMPLEMENTED` error with HTTP 501.

`extension_list` and `extension_plan` are implemented (Phase 1a and Phase 2a, see `docs/EXTENSION-PACKS.md`). Phase 3a added the six management commands and Phase 3b added `extension_verify` and `extension_progress`, the latter also accepted as `extension_progress_set`.

Phase 3a (see `docs/EXTENSION-PACKS.md`) implements `extension_inspect`, `extension_install`, `extension_remove`, `extension_toggle`, `extension_health` and `extension_logs`. Phase 3b implements `extension_verify` and `extension_progress`, aliased with `extension_progress_set`, both bound to the verified subject tenant. Phase 4 implements `aether_pack_import`, owner-only, from a validated https URL or the bounded upload route. The closing slice implements `extension_run` for the safe web ops and the subject-scoped `tmdb_set_key`, `tmdb_test_key` and `tmdb_clear_key` commands (see `docs/EXTENSION-PACKS.md`). Still 501: `extension_open`, `browser_check_probe`, `browser_check_open`, `browser_check_poll`, `browser_check_cancel`, the fork commands and the CloudStream commands.

## Boundaries kept

- No frontend source change in slice 16 (Phase 5 later changed six `src/lib` files, see `docs/EXTENSION-PACKS.md`), no media proxy route change, no container change, no mTLS, no OIDC, no release, no tag and no `marquee-releases` change.
- No file in the desktop repository was changed.
- No push was made.
- No secret value, credential or personal server URL is in this document.
- No em dash and no emoji were added.
