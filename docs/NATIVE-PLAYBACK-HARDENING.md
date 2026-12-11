# Native playback hardening

This document records the fenced sibling slice that closed the parked native playback issues found in the review of native playback commit 2d9892e. The owner decision of 2026-12-10 was to fix all parked native playback issues now, in one slice, with no deferral. The slice is a local commit only: no push, no tag, no publish and no release. Nothing in the desktop repository or the Marquee vault is changed.

## Where the slice started

- The review baseline was HEAD 2d9892e (Wire native playback through the server). Remote main was aca70bd.
- Two SubQ workers implemented the fixes in the working tree. At review time they were uncommitted.
- The scope was the parked latent issues M1 to M4 and the later items L2, L3, L4, L5, L7, L8, L9 and L10 from the native playback review, plus the desktop fail-closed token fix.

## Owner decision and review verdict

- Owner decision, 2026-12-10: fix ALL parked native playback issues now in one fenced sibling slice, no deferral. Local commit only, no push.
- Muse Ember review verdict: accept as is for local commit, no blocking defect.
- Options: A, accept as is. B, fix the hidden-resume seek first. C, hold for an mpv live retest.
- Recommendation: accept as is (option A). The hidden-page resume landed about 1.3 seconds early on the eight second sample and is recorded as a limit. The mpv engine and the mpv death retry are unit-proven only because no mpv binary was on the review machine.

## Backend fixes

- M1, no whole-request timeout: the shared reqwest `.timeout(30s)` was removed. The client now has `connect_timeout(5s)` only, matching desktop `proxy.rs`. A media body can legitimately take longer than any fixed limit.
- M2, bind refusal: `configure` refuses a bind address that is neither loopback nor unspecified with `NATIVE_LOAD_FAILED`, and `main` exits with a failure code. The input route is served on loopback, so such a bind would make the encoder input unreachable.
- M3, disk bound: the HLS window is `hls_list_size=15` with `hls_flags=delete_segments` in both the mpv and the FFmpeg output, and the sweep fails and removes a session folder over 2 GiB. The 64 MiB per-segment cap is untouched.
- M4, encoder death: a child exit without `#EXT-X-ENDLIST` is treated as a mid-stream death. When the engine was mpv there is one FFmpeg retry, stale output is cleared first, and the stale playlist is never served.
- L2, redirects: native redirects stay same-origin only. In the copied pstream proxy, stored headers cross an origin only for accept, accept-language, origin, referer and user-agent. The copied proxy keeps its same-origin behavior.
- L3, mixed plans: a plan that mixes native and web variants is refused.
- L4, FFmpeg seek: `-ss` is placed before `-i`, so the seek is input seeking.
- L5, segment body: segments stream through `range_body` instead of being buffered whole.
- L7, config alignment: `configure` runs once, and `from_env` uses the same names and defaults as the server config.
- L9, private session folders: on Windows the session directory is locked down with `icacls`, and the code fails closed when that fails.
- L10, 416 responses: a 416 carries a correct `Content-Range` header on both the file input and the upstream passthrough.
- Desktop token fix: the fail-closed `random_hex` was ported into `src-tauri/src/proxy.rs` faithfully from desktop commit 2103ea3, and every sibling caller was updated. A failed OS random source now returns an error instead of a predictable token.

## Frontend L8 fix

- `playerNativeClose` was added to `src/lib/api.ts`, and the session bookkeeping lives in the new `src/lib/player/native-sessions.ts`.
- `Player.svelte` closes native sessions on unmount, on back, at end, and when a plan is replaced once the new stream plays.
- Hidden pages close the session as well, with pause and position restore.
- It skips picture in picture, open challenges, error panels, in-flight switches and non-reloadable extension plans.
- The quality, subtitle and picture in picture controls were not changed.

## Gate

The gate was rerun independently in the review session. It was not run in the session that wrote this document, so these are the recorded review results:

- `cargo fmt --check`: exit 0.
- `cargo clippy --all-targets -- -D warnings`: exit 0.
- `cargo test`: 578 passed, 0 failed, 3 ignored. The 31 second ignored no-timeout test passed separately in 31.07s.
- `pnpm check`: 0 errors, 0 warnings.
- `pnpm build`: success, with only the pre-existing chunk-size warning.

## Live evidence

Live check through `builtin:native-sample` on the FFmpeg engine:

- The playlist returned 200 `application/vnd.apple.mpegurl`, and a segment returned 200 `video/mp2t`.
- `currentTime` advanced, `readyState` was 4, and `video.error` was null.
- The quality menu showed `Original HLS`. The subtitle control was disabled with no tracks. Picture in picture entered. Keyboard `k` and `m` worked.
- The L8 hidden and back closes fired. Mobile end close and replay worked. The loading, error offline and empty states were checked.
- No credentials appeared in the browser plan.

## Honest limits

- No mpv binary was on the review machine, so the mpv engine and the mpv death retry are unit-proven only.
- Hidden-page resume landed about 1.3 seconds early on the eight second sample.
- End close covers the active variant only.
- Mobile control bar clipping at 390px predates this diff.
- One unexplained HTTP 500 console error appeared during the desktop session and is not tied to the diff.
- `parse_range` zero-length suffix underflow is theoretical because the caller rejects zero length.
- The native reqwest `Client::new()` fallback is pre-existing.
- `segment_handler` does not recheck the 64 MiB cap after the metadata read. This is theoretical.
- An over-cap or failed session folder is removed after 60 seconds by design.
- An IPv6 unspecified bind was not tested. Only 127.0.0.1 and 0.0.0.0 were.
- The Windows ACL is proven by `icacls` output, not by a second account.
- L2 footnote: browser Range, If-Range and Accept-Encoding identity still cross redirect hops, but they carry no credentials.
- The desktop end needs no change. The desktop already has commit 2103ea3.

## Boundaries

No push, tag, publish or release. No desktop repository change and no Marquee vault change. No secret, credential, personal server URL or email is recorded in this slice. Only the sibling vault note for this slice was written outside the repository.
