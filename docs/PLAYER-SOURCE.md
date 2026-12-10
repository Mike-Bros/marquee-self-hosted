# Player source: built-in playback plans on the server

Marquee Self-Hosted is a separate self-hosted multi-user product for a homelab. It is not a refactor of the Marquee desktop app. This document records slice 17: the `player_source` command on the web server, which lets the built-in public-domain playback entry play from the web player.

Code folder: `REPO_PLACEHOLDER`

Sources: `src-tauri/src/server/dispatch.rs` (command and dispatch arm), `src-tauri/src/server/mod.rs` (router tests), `src-tauri/src/player.rs` (copied core plan logic, unchanged), `src-tauri/src/db/scoped.rs` (scoped settings read, unchanged).

## Commands implemented

| Command | Arguments | Result |
| --- | --- | --- |
| `player_source` | `{ "titleId": "<title id>" }` | A `PlaybackPlan` |

`player_source` is sent as `POST /api/invoke` with `{"command":"player_source","args":{"titleId":"..."}}`. The argument name and the plan field names match `src/lib/api.ts` and the Rust DTOs in `src-tauri/src/player.rs`: `titleId`, `title`, `year`, `url`, `kind`, `variants`, `defaultVariantId`, `durationSec`, `poster`, `subtitles`, `headers`, `licenseLabel`, `licenseUrl`, `sourcePage`, `sourceName`, and the optional media server fields that stay absent for built-in sources.

Rules kept by the handler:

- Only a title id crosses the boundary. The client never supplies a URL, a header or a token.
- A missing, null, non-string or blank `titleId` is a validation error (HTTP 400, `VALIDATION`).
- A missing or reserved subject is refused before the command runs (HTTP 401, `UNAUTHORIZED`). The reserved maintenance subject cannot be claimed by a request.
- An unknown title id is refused by the copied core with `PLAYBACK_REJECTED`. It is not turned into demo data.
- The shared `AppError` envelope and the existing status mapping are unchanged.

## Core functions reused

- `player::plan_for_title_with_quality` in `src-tauri/src/player.rs`, the same entry point the desktop command uses. It calls `plan_for_title`, validates every URL with `validate_https_url` against the built-in host allowlists, rejects paid services, private hosts, userinfo and non-default ports, and picks the default variant with `pick_default_variant`.
- `player::PlaybackPlan` and its nested DTOs (`PlaybackVariant`, `PlaybackSubtitle`, `PlaybackHeader`), serialized in camel case.
- `db::scoped::settings_get` for the caller's own `defaultQuality` setting. Settings are per user and the statement binds the resolved user id.
- `db::scoped::resolve_or_claim` for identity, the same entry point every web command uses.

No player logic was rewritten, and `src-tauri/src/player.rs` is unchanged.

## What works for the built-in public-domain entry

The entry `builtin:night-of-the-living-dead-1968` resolves to the Night of the Living Dead plan: an MP4 from the Internet Archive allowlist, one `original` variant, 5717 seconds, the public-domain license label and the Internet Archive source page. The web player receives the same plan shape it already uses in the no-backend preview, so it can load the video, show the license and reach the source page.

The plan is shared metadata. The only user-scoped input is the quality preference, read through `db::scoped`, so no tenant-owned row is needed to play a built-in source. There is no upstream token on this path and none is returned to the browser.

## What still needs a real media server

These command names still answer the structured `NOT_IMPLEMENTED` error with HTTP 501:

- `media_playback_plan`
- `media_transcode_stop`
- `media_progress_set`
- `media_playback_open`
- `player_source_open`
- `player_native_open`
- `player_native_command`

`media_playback_plan` needs a connected media server, a stored credential, transcode registration and a live upstream to prove a real plan. Without a live server a success would be fabricated, so it stays unimplemented. The authenticated same-origin media routes under `/media/{server_id}` already exist, but no command builds their URLs yet.

`player_source_open` opens the source page in the desktop browser. On the server there is no browser to open, and the current frontend expects the backend to do it. Returning a link without opening it would report a success that did not happen, so it stays unimplemented until a frontend change lets the web client open the link itself. Playing the built-in entry does not need it.

## Tests

Added in `src-tauri/src/server/mod.rs`, each driving the real router with the front proxy proof middleware:

- `player_source_returns_the_public_domain_plan`: the public-domain title returns HTTP 200 with the expected plan fields, one web-decoded variant, no server or session fields.
- `player_source_plan_carries_no_upstream_token`: the response text contains no token, key, authorization, secret or password marker, and every plan URL has no userinfo, no password and no query string.
- `player_source_requires_a_title_id`: no args, null, blank and a number each answer HTTP 400 `VALIDATION`.
- `player_source_refuses_a_missing_or_reserved_subject`: a blank subject and the maintenance subject each answer HTTP 401 `UNAUTHORIZED`.
- `player_source_rejects_an_unknown_title`: an unknown built-in id answers `PLAYBACK_REJECTED` with a diagnostics id, never a made-up plan.
- `unimplemented_command_returns_not_implemented`: updated to use `media_playback_plan`, which still answers HTTP 501 with `NOT_IMPLEMENTED`.

## Verification actually run

Run from `REPO_PLACEHOLDER\src-tauri` in this session on 2026-12-10:

```
cargo test
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
```

Results:

- `cargo test`: exit code 0. 548 passed, 0 failed, 2 ignored (the two pre-existing live-service smoke tests that need environment credentials). Binary and doc tests: 0.
- `cargo fmt --all -- --check`: exit code 0.
- `cargo clippy --all-targets -- -D warnings`: exit code 0.

Not verified in this session: a browser click-through of the player entry and playback of the archive.org file, because this session had no browser run. The plan payload is covered by the router tests above.

## Boundaries kept

- No frontend source change and no media proxy route change.
- No container change, no mTLS, no OIDC, no release, no tag and no `marquee-releases` change.
- No push. The commit is local.
- No secret value, credential or personal server URL in this document.
- No em dash and no emoji.
