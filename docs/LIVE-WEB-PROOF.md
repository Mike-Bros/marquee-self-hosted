# Live web proof

This document records the completed live browser verification of the self-hosted product at commit `c6f1c10`. It is documentation only: no product code was changed by this writeback. It records what the verification run actually exercised through the product UI, what it found, and what remains explicitly unverified.

No secret value, credential or personal server URL is recorded here. Throwaway credentials were used for a local mock server only.

## Setup

- Repository state at the start of the run: HEAD and remote `main` were both `c6f1c10`, and the tracked tree was clean.
- A fresh debug server and fresh frontend `dist` were built from `c6f1c10` into `TEMP_PLACEHOLDER\marquee-proof`, outside the repository tree.
- Installed Edge was driven headless through the actual product UI against that build, through a proof-injecting front proxy.
- At the end of the run the server and the proxy were stopped, all temporary scratch was deleted, and the git tree was left unchanged.

## Proxy gate and first subject

- A direct request to `/healthz` without proof was refused with 401.
- The same request through the proof-injecting proxy returned 200.
- The first subject claimed the owner role with tenant Personal.

## Settings

The Settings page rendered the Appearance, Playback, Region, Sources, Jellyfin and Plex panels, and Metadata. Rendering those panels is not the same as using a real Plex server: no real Plex server was used in this run (see the unverified list below).

## Jellyfin loopback mock and playback

- A loopback Jellyfin mock was used. No real Jellyfin server was contacted.
- The private-network grant was shown for `127.0.0.1`, was checked, and the mock connected with throwaway credentials (recorded in the run as server 10.10.7).
- The library showed Proof Movies with 1 item, and Play was pressed.
- The same-origin route `/media/{server}/Videos/movie-1/stream.mp4` played: `currentTime` advanced from 3.70 to 19.78, `readyState` was 4, `video.error` was null, `paused` was false, the video size was 640x360, and the duration was 60.
- Controls were visible: Back, Pause, back 10s and forward 10s, Mute, Quality 360p, Subtitles English, PiP, and Fullscreen. The subtitle menu showed Off and English, with text sizes.
- `media_progress_set` returned 200 four times. The database row in `media_playback` recorded `position_sec` 23 of 60, and a replay resumed at 25.74 and advanced from there.

## Stremio addon attempts

Three addon attempts were made through the UI. Each was refused before any fetch by an exact validation, and no validation was weakened:

- An `http` manifest was refused as not https.
- An `https` manifest with `127.0.0.1` was refused as a non-default port.
- An `https` manifest with a private host was refused as public-only.

There was no addon list, no streams and no playback from these attempts. No real Stremio addon was used.

## External open

- External open worked twice in the run.
- From Settings, the Jellyfin "Open in browser" action opened the mock web page in a new tab.
- An offer tile opened `offer_open` with a 200 response and a justwatch search tab, with no popup-block notice. This was a demo offer flow, not an offer open on a stored non-demo title.
- The extension picker open path was unreachable in this run because no source-link rows appeared for demo titles.

## Browser-check panel

The browser-check panel was not reproduced. The probe requires a public-https same-origin entry derived from an extension plan, so a loopback mock is refused upstream. There was no challenge panel and no real solve. No Cloudflare challenge was solved in this run.

## Built-in public-domain entry

- The built-in Night of the Living Dead entry played from archive.org.
- `currentTime` advanced from 0 to 2.25, the duration was 5717.21, `readyState` was 4, `video.error` was null, and the video size was 640x480.
- Quality showed Original and no subtitles were offered.
- The PiP button was enabled and `document.pictureInPictureEnabled` was true. Entering PiP was proven. The exit click was not actionable in headless Edge.

## Console and page errors

- Page errors: zero in every pass.
- Console errors were the known still-501 `image_cache_resolve` errors, repeated per artwork, plus `image_cache_stats` once.
- `catalog_home` returned 500 with a `NO_TMDB_KEY` envelope and a labelled demo fallback.
- One library error in pass 1 was caused by the mock missing a route. It was fixed in the mock, not in the product.

## UX findings (non-blocking)

These two findings are recorded as non-blocking issues. Neither was fixed by this verification or this writeback.

1. Continue watching rail gap for media-server playback: the Continue watching rail did not include the Jellyfin item, because `continue_list` reads catalogue `playback_state` while media progress lives in `media_playback`. Progress is saved and resumed (see the replay resume above), but it is not surfaced in that rail.
2. Demo notices beside a real connected mock: the library and detail pages still showed Preview data and Demo mode notices even with the real (mock) server connected and playing, because the demo flag follows TMDB key absence rather than media-server connection state.

## Explicitly unverified

The following were not verified in this run and are not claimed here:

- A real Jellyfin or Plex server.
- The Plex UI against a real server.
- A real Stremio addon and playback from it.
- A real Cloudflare challenge and cookie solve.
- Extension picker open.
- Offer open on a stored non-demo title.
- PiP exit in headless Edge.
- Subtitle rendering on the built-in sample.
- Non-501 console cleanliness beyond the items listed above.

## Cleanup

The verification run stopped the server and the proxy, deleted all temporary scratch under the proof folder, and left the git tracked tree unchanged. This writeback adds only this document in the repository (committed separately, local only, no push).
