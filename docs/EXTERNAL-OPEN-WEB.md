# External open web slice: web-safe external opening for extension, player source and offer commands

Marquee Self-Hosted is a separate self-hosted multi-user product for a homelab. It is not a refactor of the Marquee desktop app. This document records the accepted web-safe external-open slice: `extension_open`, `player_source_open` and `offer_open` are now web dispatch arms that return a token-free URL for the browser to open.

Code folder: `REPO_PLACEHOLDER`

## The three commands

Three commands are now web dispatch arms with the exact desktop command names:

| Command | Purpose |
| --- | --- |
| `extension_open` | Re-resolve the chosen extension embed in the caller's tenant and return the validated page URL |
| `player_source_open` | Resolve the built-in source page by title id and return the validated page URL |
| `offer_open` | Mirror the desktop offer algorithm and return a validated provider page |

Subject and tenant come from the verified proxy identity, resolved before handler logic runs. Handlers use strict `deny_unknown_fields` shapes at both levels and do not read a tenant, user or subject from the request body.

All three return a token-free URL for the browser to open only under `isWebBackend`. No upstream URL, token, header or secret reaches a browser payload or log. Refusals are fixed messages, and errors are scrubbed of `externalUrl`.

## extension_open: index-based design and why it differs from desktop

On the web, `extension_open` takes an index-based shape rather than a URL:

```text
{input:{extensionId, tmdbId, type, season, episode, imdbId, embedIndex}}
```

The desktop Tauri branch keeps the flat shape `{extensionId, externalUrl}` and is unchanged.

The web shape differs because `sanitize_web_run` replaces embeds with `source-link-{index}` placeholders, so a real upstream embed URL never reaches the browser in the web run payload. There is therefore no safe URL for the browser to hand back. Instead, `ExtensionService::open_link_scoped` re-resolves the pack in the caller's tenant by extension id and embed index, and never accepts a URL, header, token, local path or tenant field from the browser.

## player_source_open and offer_open

`player_source_open` resolves the built-in source page by title id only. The browser sends no URL.

`offer_open` mirrors the desktop offer algorithm, with region taken from scoped settings, and returns a validated provider page.

## Shared validator

A shared validator in `ext/net.rs` guards all three destinations before any URL is returned to the browser. It refuses:

- Unsafe schemes.
- Userinfo in the URL.
- Token-named query and fragment parameters, including percent-encoded, double-encoded and encoded-name separators.

Refusals use fixed messages. Errors are scrubbed so that no `externalUrl` value reaches a browser payload or a log.

## Frontend web-only opening

The frontend opens the returned token-free URL only under `isWebBackend`. The desktop Tauri branch keeps its existing flat shape and behaviour and is unchanged.

The web-only `extensionOpenLink` helper calls the transport unconditionally, but its only caller is the web picker branch. See the residuals below.

## Still returning 501

The 501 test was updated only for the implemented commands. These commands remain 501 on the web surface:

- `fork_registry_preview`
- `fork_registry_import`
- `cloudstream_preview`
- `cloudstream_import`
- `player_native_open`
- `player_native_command`
- `update_feed_probe`
- `image_cache_resolve`
- `image_cache_stats`

The browser-check commands were already implemented at HEAD and were correctly left untouched by this slice.

## Code files in this slice

- Modified: `src-tauri/src/ext/net.rs`
- Modified: `src-tauri/src/ext/service.rs`
- Modified: `src-tauri/src/server/dispatch.rs`
- Modified: `src-tauri/src/server/mod.rs`
- Modified: `src/lib/api.ts`
- Modified: `src/lib/components/PstreamStreams.svelte`
- Modified: `src/lib/pstream.ts`
- New: `src-tauri/src/server/external_open.rs`

## Gates and verdict

Muse Ember reviewed this slice and accepted it for writeback and local commit with no blocker. The reviewer re-ran the gates:

- `cargo fmt --all -- --check` exited 0.
- `cargo clippy --all-targets -- -D warnings` exited 0.
- `cargo test` reported 686 passed, 0 failed and 3 ignored.
- `pnpm check` reported 0 errors and 0 warnings.
- `pnpm build` succeeded, with only the pre-existing chunk warning.

Build output was restored after the review build and the three new hashed assets from that build were deleted. The reviewer ran the gates with `CARGO_BUILD_JOBS=2` because a heavy-helper reservation was refused.

Verdict: accept for writeback and local commit.

## Residuals and limits

These limits are recorded honestly and remain open:

- No real browser click-through was run, and no live paid-provider offer page, built-in source page or extension embed was opened. All evidence is router and unit tests plus type and build checks. This document does not claim that a real page was opened.
- `window.open` after an await can still be popup-blocked, and the honest opener error appears in that case.
- No live extension pack was resolved against a real provider. A live pack could return a different embed order between picker and click. This is the same index design already accepted by `extension_plan`.
- Catalogue titles and stored offer links are global rows with no tenant column, as on desktop, so tenants see the same stored offer link for a title.
- Token scanning is name-based: path-embedded tokens and non-token-named signed parameters are not scanned, matching desktop. A catalogue title literally containing `token=` would fail closed.
- `player_source_open` for an unknown title answers `PLAYBACK_REJECTED` at HTTP 500, identical to existing `player_source` behaviour.
- An over-length trimmed `imdbId` is silently dropped rather than refused, though the picker cannot produce one and the impact is self-inflicted.
- Hyphenated or suffixed token names, and names such as `auth`, `key`, `session`, `password` and `secret`, are not refused by name, though token-valued needles are caught. Offer and player destinations are host allowlisted, and extension destinations are the package page the user chose.
- The web-only `extensionOpenLink` calls the transport unconditionally, but its only caller is the web picker branch.
- `validate_browser_open_url` alone does not check private hosts or nonstandard ports. Player source hosts are allowlisted, offer validation checks those, and extension uses `public_https_url`.
