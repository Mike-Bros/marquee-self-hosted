# Continue watching and demo labels

This document records an accepted slice from HEAD `05aea1d` fixing two UX defects found in the live browser proof recorded in `docs/LIVE-WEB-PROOF.md`. No secret value, credential, token or personal server URL is recorded here.

## Defect 1: Continue watching rail missed media-server playback

Finding: the Home Continue watching rail did not include Jellyfin media-server progress, because `continue_list` reads catalogue `playback_state` while media progress lives in `media_playback`. Progress was saved and resumed on replay, but it was not surfaced in that rail.

Fix:

- Added a `media_continue_list` companion command. It reads `media_playback` joined to `media_servers` and to the cached `media_items`, and requires both `mp.tenant_id = scope` and `ms.tenant_id = scope`, so a row is returned only for a tenant that owns the server.
- It returns the server kind and name, cached item metadata, position, duration, percent and timestamp.
- Artwork is rewritten to the authenticated same-origin `/media/<serverId>/...` proxy, or dropped if the rewrite fails. No token, upstream URL or base URL is returned in the DTO.
- The Home Continue watching rail merges these entries with catalogue entries by recency, skips disconnected and near-complete rows, and resumes through the watch route.
- The existing `continue_list` response shape is untouched.

Tests:

- `media_continue_list_is_scoped_to_the_tenant_that_owns_the_server` in `src-tauri/src/db/scoped.rs`.
- A Jellyfin web flow test in `src-tauri/src/server/media.rs` proving Alice sees the item, Bob does not, and no token or upstream URL leaks.

## Defect 2: Demo notices beside a real connected server

Finding: Jellyfin and Plex library and detail pages, and the Home rail, still showed Preview data and sample-clip notices even with a real connected server, because the demo flag followed TMDB key absence rather than media-server connection state.

Fix:

- Added the pure helper `src/lib/media-demo.ts`, `mediaDemoNotice`, gating Jellyfin and Plex library, detail and Home rail notices on `hasBackend()` instead of the TMDB demo flag.
- Real connected servers no longer show Preview data or sample-clip labels.
- The genuine browser-preview sample catalogue keeps those labels.
- TMDB key absence messaging elsewhere is unchanged.

Test:

- `tests/media-demo.test.ts`, wired as `pnpm test`, proves both providers and surfaces.

## Review verdict and gates

Muse Ember reviewed the slice independently and accepted it as is with no fix required, after rerunning all gates:

- `cargo fmt --check` exit 0.
- clippy with `-D warnings` exit 0.
- `cargo test`: 687 passed, 0 failed, 3 ignored.
- `pnpm check`: 0 errors.
- `pnpm test`: 2 passed.
- `pnpm build` exit 0, with only the pre-existing chunk-size warning.

Verified by code in that review: tenant scoping on both `media_playback` and `media_servers`, same-origin artwork proxy-or-drop, no token or upstream URL in the DTO, `hasBackend` demo gating, Home rail merge and resume, and `ProxyManager::same_origin` plus `PstreamProxy::without_loopback_listener` untouched.

## Non-blockers and limits

- No live real-server verification of these two fixes has been run yet. This document does not claim a real-server check. Evidence for the slice is code review, the scoped and web flow tests named above, the frontend unit test, and the rerun gates listed above.
- The artwork images on the real Jellyfin library are a separate open defect being handled in its own slice. They are not fixed or claimed fixed here.

## Files in the accepted diff

- `package.json`
- `src-tauri/src/db/media.rs`
- `src-tauri/src/db/scoped.rs`
- `src-tauri/src/domain.rs`
- `src-tauri/src/jellyfin/service.rs`
- `src-tauri/src/plex/service.rs`
- `src-tauri/src/server/dispatch.rs`
- `src-tauri/src/server/media.rs`
- `src/lib/api.ts`
- `src/lib/components/Home.svelte`
- `src/lib/components/JellyfinDetail.svelte`
- `src/lib/components/JellyfinLibrary.svelte`
- `src/lib/components/PlexDetail.svelte`
- `src/lib/components/PlexLibrary.svelte`
- `src/lib/components/ResumeCard.svelte`
- `src/lib/state/home.svelte.ts`
- `src/lib/media-demo.ts`
- `tests/media-demo.test.ts`

This writeback adds only this document in the repository, alongside the accepted slice files above. No code was changed by this writeback.
