# Player browser check

This document records slice 18, a final browser check of the player entry for the built-in public-domain title. It is verification and documentation only: no product code, frontend, route or container change was made, and the application proof middleware was not changed.

## Exact steps

1. Repository state: branch `main` at `a9ef043` (slice 17, player source playback plans on the server). The server binary was rebuilt at that commit with `cargo build --manifest-path src-tauri/Cargo.toml --bin marquee-self-hosted-server` (exit 0).
2. A temporary starter script outside the repository generated two fresh secret values in its own process memory: one front proxy proof value and one app secret key value. Neither value was written to a repository file, a log, a note or a message, and neither value was printed.
3. The starter script set process-only environment values and started two local processes in the background:
   - The sibling server on `127.0.0.1:18791`, with `MARQUEE_BIND_ADDR=127.0.0.1:18791`, `MARQUEE_DATA_DIR` pointing at a temporary data folder outside the repository, and `MARQUEE_DIST_DIR` pointing at the repository `dist` folder.
   - A minimal Node.js `http` reverse proxy on `127.0.0.1:18794` forwarding every request to `127.0.0.1:18791`. The proxy overwrote any incoming proof and subject headers and injected `x-marquee-proxy-proof` and `Remote-User: player-check`. The proxy script lived in the temporary folder outside the product tree and was deleted after the run.
4. Direct access without proof was checked before any browser step:
   - `GET http://127.0.0.1:18791/healthz` without proof returned HTTP 401.
   - `POST http://127.0.0.1:18791/api/invoke` without proof returned HTTP 401.
   - The same health request through the proxy returned HTTP 200 with body `{"status":"ok"}`.
5. The plan was also read through the proxy with `POST /api/invoke` and command `player_source` for title id `builtin:night-of-the-living-dead-1968`. It returned HTTP 200 with a playback plan: title Night of the Living Dead, year 1968, kind `mp4`, duration 5717 seconds, one variant with id `original`, decoder `web` and label Original, an empty headers list, an empty subtitles list, the public domain license label and license URL, the Internet Archive source name and source page, and archive.org https URLs for the media file and the poster. No server id or session field was present, and the media, poster, source page and license URLs had no query string and no userinfo.
6. The browser was opened on the proxy address at the home route. The first-run page was shown. The "Use the demo catalogue" button was clicked, and the demo home page loaded with a Public domain section for Night of the Living Dead (1968, Internet Archive, free to stream) with a Play link labelled "Play Night of the Living Dead in Marquee".
7. That Play link was clicked with a real mouse click. The page moved to the watch route for `builtin:night-of-the-living-dead-1968` and the page title became the Night of the Living Dead title with a Marquee suffix. The full page address contained only the local proxy address and the hash route with the public title id. It contained no token and no secret value.
8. The player view was snapshotted three times while it loaded and played, a screenshot was captured, and the video element was inspected. The browser tab was then closed.

## Screenshot

- `.openchamber/screenshots/player-playing-2026-12-10T20-46-48-200.jpg` (the filename timestamp is the browser tool clock). The image shows a black-and-white film frame of a rural road with the on-screen production card text "AN IMAGE TEN PRODUCTION". The player control overlay is not visible in the captured image, so the timecodes and controls below come from the snapshots taken around the capture, not from the image alone.
- Earlier slice 13 screenshots remain in the same local folder. Screenshots are local evidence and were not committed.

## What was observed

Playback plan shown: yes, through the player state and the proxy plan read in step 5. The player view showed the Internet Archive source, the year 1968, the MP4 kind, the title Night of the Living Dead, a total duration of 1:35:17 (5717 seconds, matching the plan), an AUTO label, a Quality control labelled Original (matching the single `original` variant), and a subtitles control labelled "No subtitles for this source." (matching the empty subtitles list).

Player attempts to load the source: yes. The first player snapshot, taken right after the click, showed the Buffering state at 0:00, a large Play overlay button, and the seek, play, back 10 seconds, forward 10 seconds, mute, volume, quality, subtitles, picture in picture and fullscreen controls.

Remote MP4 playing: yes, observed directly. The Buffering text then cleared. The next snapshot showed 0:03 elapsed and a Pause button in place of the Play button, with the large Play overlay gone. A later snapshot showed 0:34 elapsed with the Pause button still present. The inspected `video` element (selector `video.video`) filled the player area. The screenshot frame in the Screenshot section is a film frame from the stream. This run therefore observed the archive.org MP4 actually playing, not only a plan returned. The film was not watched to the end.

Console and page errors: none. No logged errors were reported in any browser snapshot (first-run home, demo home, player buffering, player playing), and no page error dialog appeared. The server and proxy log files contained no error lines: the proxy log held only its listening line, and the server log files were empty when the processes were stopped.

Token and secret scan: no token or secret value appeared in rendered copy or in URLs. The page address held only the local proxy address and the hash route with the public title id. The rendered text and element labels in the snapshots contained no proof value, no credential wording and no query token. The plan URLs checked in step 5 had no query string, no userinfo and no token material, and the plan headers list was empty.

Copy scan of the player view: the rendered player copy contained no emoji and no em dash character. The only non-ASCII punctuation in the player view text was the middle dot separator used in the source line and in the page title. A leftover announcement from the demo catalogue click ("Demo sources restored locally. Your saved settings were not changed.") was still shown in the player view and also contained no emoji and no em dash.

## What could not be observed

- Audio output. The browser tool cannot confirm sound, and no listening check was performed.
- License text rendering in the player view. The license label and URL were confirmed in the plan payload read through the proxy, but the rendered player text in the snapshots did not include a license line.
- Seeking, quality switching, subtitles, picture in picture and fullscreen behaviour. The controls were present and labelled, but only their presence was observed.
- Playback to the end of the film, resume behaviour and progress saving for this title.
- Any real media server playback. No media server was configured, and the real media server commands remain not implemented as recorded in docs/PLAYER-SOURCE.md.
- A live TMDB catalogue. No TMDB key was configured; the demo catalogue was the intended state for this run, as in slice 13.
- Multi-user isolation in the browser. One subject, `player-check`, was used.
- The container image and any browser other than the OpenChamber browser panel.

## Exact tools used

- PowerShell (shell tool) for the temporary starter script, the cargo build, the direct and proxied HTTP checks, process start and stop, and cleanup.
- Node.js v26.12.1 `http` module for the temporary proof-injecting reverse proxy (temporary scaffolding outside the repository, deleted after the run). The proxy injected headers only; it did not change any application middleware or route.
- The OpenChamber browser panel (`openchamber_web`) with these actions: `browser.open`, `browser.snapshot`, `browser.click`, `browser.wait`, `browser.inspect`, `browser.capture` and `browser.close`. Every page load and every click went through the proxy on port 18794.

## Cleanup

The browser tab opened for this check was closed with the browser tool. The server and proxy processes were stopped by process id, both ports (18791 and 18794) were verified free afterwards, and both process ids were verified gone. The temporary data folder (database, image cache and secret store), the proxy script, the starter script and the log files were deleted. No background process from this run remains. The screenshot listed above is kept as local evidence under `.openchamber/screenshots` and was not committed.

## Boundaries kept

No product code change, no frontend change, no proxy route change in the product, no container change, no mTLS, no OIDC, no release, no tag, no `marquee-releases` change and no push. The desktop repository was read only for a before-and-after status fingerprint and was not changed. No secret value or personal server address appears in this document.
