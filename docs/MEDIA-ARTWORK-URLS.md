# Media artwork URLs

This document records an accepted slice on top of local HEAD `70c391d` fixing front-page media-server artwork that showed no image on a real connected Jellyfin server. No secret value, credential, token or personal server URL is recorded here.

## Defect

Finding: on a real connected Jellyfin server, front-page cards had no artwork while title detail pages showed cover and per-episode art.

Cause: media-server artwork URLs are same-origin paths under `/media/...` served by this app's proxy. The frontend artwork helper in `src/lib/data/tmdb.ts` treated every non-absolute path as a TMDB image path and prefixed it with the TMDB image base, so same-origin media paths became broken TMDB URLs on cards that use the shared poster helpers.

## Fix

In `src/lib/data/tmdb.ts`, the `tmdb()` function now returns a path unchanged when it starts with `/media/`, after the existing absolute-URL check and before TMDB size prefixing:

```ts
// Media-server artwork is a same-origin path served by this app's proxy.
if (path.startsWith("/media/")) return path;
```

All poster, backdrop, thumb and detail helpers delegate to `tmdb()`, so `PosterCard` on the Jellyfin library, Plex library and the Home rail plus `ResumeCard` are fixed through that one choke point. Genuine TMDB prefixing, absolute URL passthrough and empty-path behaviour are unchanged. Query strings on media paths pass through unchanged because the path is returned as supplied. No token, upstream URL or personal address reaches the browser through this change.

`package.json` test script now runs both test files:

```json
"test": "node --test tests/media-demo.test.ts tests/tmdb-artwork.test.ts"
```

New test file `tests/tmdb-artwork.test.ts` carries four tests:

- Same-origin media artwork passes through `posterUrl`, `backdropUrl` and `thumbUrl` unchanged, including a media path with a query string.
- A TMDB path keeps its size prefix.
- An absolute artwork URL passes through unchanged.
- An empty artwork path stays empty.

## Review verdict and gates

Muse Ember reviewed the fix and accepted it as is with no required fix. The gates below were reported by the implementation child and independently rerun by the reviewer. They are recorded here as the reviewer's reruns, not as checks run by this writeback.

- `cargo fmt --check` pass.
- clippy with `-D warnings` pass via heavy claim.
- `cargo test`: 687 passed, 0 failed, 3 ignored, via heavy claim.
- `pnpm check`: 0 errors.
- `pnpm test`: 6 passed.
- Vite build to a temp outDir pass, with only the pre-existing chunk-size advisory.

The reviewer did not rerun the exact in-place `pnpm build` because it writes tracked `dist`. The temp outDir Vite build passed and `tsc --noEmit` was covered by `pnpm check`.

Verified in that review:

- `src/lib/data/tmdb.ts` `tmdb()` at line 10 returns paths starting with `/media/` unchanged after the absolute-URL check, and all poster, backdrop, thumb and detail helpers delegate to that choke point.
- No Rust file changed, so `ProxyManager::same_origin`, `PstreamProxy::without_loopback_listener`, the front-proxy middleware, the media handler tenant check and all 501 stubs are byte-identical to HEAD `70c391d`.
- The reviewer mutation-tested the guard in a temp copy: removing it makes a test fail with the TMDB-prefixed URL.
- `dist` has no diff.

## Non-blockers and limits

- `detailPosterUrl`, `logoUrl` and `providerLogoUrl` are not asserted directly in the new tests, but they delegate to the same `tmdb()` function.
- The guard matches the literal lowercase `/media/` prefix emitted by `same_origin_base` and both `proxy_media_url` builders. A hypothetical genuine TMDB path beginning `/media/` would pass through, but no such path exists in the codebase.
- Live real-server poster verification is still pending. This document does not claim a real-server check. Evidence for the slice is code review, the four frontend unit tests, the mutation check and the rerun gates listed above.

## Files in the accepted diff

- `docs/MEDIA-ARTWORK-URLS.md` (this document, added by the writeback)
- `package.json`
- `src/lib/data/tmdb.ts`
- `tests/tmdb-artwork.test.ts`

The accepted implementation diff on top of HEAD `70c391d` is only `package.json`, `src/lib/data/tmdb.ts` and the new `tests/tmdb-artwork.test.ts`. This writeback adds only this document in the repository, alongside those accepted slice files. No code was changed by this writeback.
