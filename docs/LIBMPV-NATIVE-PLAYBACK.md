# libmpv native playback

Marquee Self-Hosted is a separate self-hosted multi-user product. This document records the native playback swap: what was wired, which formats now play, how the recorded security shape is kept, what was verified in this session and what remains open. It is not an options study and it changes nothing in the desktop repository.

The parked issues from the review of the first native playback commit were fixed in a later hardening slice, recorded in `docs/NATIVE-PLAYBACK-HARDENING.md`.

## Why a server process is needed

The browser has no mpv video surface. The copied desktop native player draws into a Tauri window, which the self-hosted web client does not have. So the smallest bridge is: the server runs the mpv player for one native stream, mpv decodes the source and encodes HLS with H.264 and AAC, and the existing hls.js path in `src/lib/components/Player.svelte` plays that stream. Server transcode stays available as the fallback. Browser playback is unchanged.

No native capability was removed. The browser path, the native path and the server transcode path all remain.

## What changed

- `src-tauri/src/server/native_player.rs` is the bridge. It owns one mpv process per stream, the private `mpv.conf`, the argv, the temporary output folder, a global cap of four streams, a per-user cap of two, a 120 second idle timeout, a six hour lifetime cap, and cleanup that kills the process and removes its folder.
- `src-tauri/src/player.rs` adds the built-in `builtin:native-sample` record. It is an eight second CC0 test pattern, generated for this repository, compiled into the server binary, and routed to the native decoder until the server rewrites it.
- `src-tauri/src/server/dispatch.rs` rewrites every native plan variant through the native bridge. It also adds `player_native_close`, an owner-checked stop command. `player_source` still never accepts a URL from the WebView.
- `src-tauri/src/server/mod.rs` mounts the browser playlist and segment routes behind the existing front proxy middleware, and mounts the loopback input route outside it with its own loopback peer and token checks.
- `src-tauri/src/state.rs` and `src-tauri/src/main.rs` own the manager, configure the real bind address and data folder, and start the reaper.
- `Dockerfile` installs `mpv` and `ffmpeg` in the runtime image. The Debian mpv package provides the libmpv-based player used by the server, and the existing mpv license texts under `public/licenses/native` still cover it. FFmpeg is only the fallback when the mpv binary cannot be started.

## Formats

`src-tauri/src/ext/format.rs` still decides native versus web. The native route covers MKV, MPEG-TS, HEVC, MPEG-2, AC3 and EAC3. Whatever mpv can decode is encoded to HLS with H.264 video and AAC audio, which a browser can play through hls.js. MP4, WebM and HLS sources keep the web path.

The first proven format is MKV. The proof fixture is H.264 plus AAC in Matroska, eight seconds, 320x180. The same path accepts an upstream HTTP or HTTPS URL, keeps the upstream headers on the server, and never puts them in the browser plan.

## Security shape

- The WebView supplies no mpv option and no mpv command. Rust writes every option in a private `mpv.conf` and every argv entry. The browser plan carries only a relative playlist path.
- mpv opens only `http://127.0.0.1:<port>/native-input/<32 hex session>/<64 hex token>/media`. The URL validator accepts only plain HTTP on `127.0.0.1`, a real port, that exact path shape, no userinfo, no query and no fragment. The input route is outside the front proxy middleware because mpv cannot send Remote-User proof; it fails closed unless the peer address is loopback and the per-session token matches.
- The browser playlist and segment routes are behind the front proxy middleware. The session stores the owning Remote-User subject, and another signed-in user gets 404, not the stream.
- The upstream URL and any upstream request header stay in server memory. The browser receives no upstream token or header.
- The mpv config disables user config, scripts, key bindings, on-screen controls, external extractors, automatic external subtitles and resume state.

## Player controls

The quality menu, subtitle menu and picture in picture control were not removed or hidden.

- Quality stays interactive. For a native stream it shows one entry, `Original HLS`, with the existing note that the source has one quality.
- Subtitles stay present. The control is enabled when the plan or the HLS stream has subtitle tracks. The eight second test pattern has none, so the control reads `No subtitles for this source.` and its menu does not open. Embedded MKV subtitle tracks are not yet extracted into the HLS output; that is listed as open below.
- Picture in picture stayed available, and the browser check entered picture in picture successfully.

## Verified in this session

Commands run in `src-tauri` with the repository toolchain:

- `cargo fmt --check`: passed with no output.
- `cargo clippy --all-targets -- -D warnings`: passed, no warnings.
- `cargo test`: 560 passed, 0 failed, 2 ignored, plus the main binary and doc test targets with 0 tests. The 2 ignored tests are the existing live TMDB smoke test and the existing ignored case.

Live server check with a locally generated MKV test pattern through the running server:

- The server ran from the local debug binary on loopback with a temporary data folder, the local mpv binary and the local FFmpeg binary. No Docker image was built in this session.
- `player_source` for `builtin:native-sample` returned kind `hls`, one `original` variant, decoder `web`, no headers, and a relative `/native/<32 hex>/master.m3u8` URL. The upstream fixture path, mpv config and token were not in the plan.
- The playlist returned `200` with `application/vnd.apple.mpegurl`; the first segment returned `200` with `video/mp2t`.
- With the mpv binary path pointed at a missing file and FFmpeg left available, the same plan produced an HLS playlist and a `200` `video/mp2t` segment through the FFmpeg fallback.
- A second signed-in subject received `404` for the playlist. A correct-shaped session with a wrong 64 hex input token received `403`. A traversal segment path received `404`.
- Playwright Chromium 1243 loaded `#/watch/builtin%3Anative-sample` with the front proxy proof headers. The video element reported `currentTime` 4.027 at the first read and 7.034 three seconds later, a measured advance of 3.007 seconds. Duration was 8.104, `readyState` was 4, video size was 320x180, and `video.error` was null.
- The quality menu opened with `QUALITY / Original HLS / This source has one quality.` The subtitle control was present with `aria-disabled=true` and `No subtitles for this source.` Picture in picture entered successfully and `document.pictureInPictureElement` was true.
- The screenshot `native-player-playing.png` in the session temp folder shows the test pattern with its burned-in timecode at 00:00:06.917.
- The browser console and network log still show errors from features outside this swap: `title_detail` returns 500 because no TMDB key is configured, and `image_cache_resolve`, `stremio_addon_streams` and `extension_list` remain unimplemented 501s. A local Kaspersky browser injection also logs CORS errors. No error came from the native playlist, the segments or the video element.

## Remaining open

- Embedded MKV subtitle tracks are not extracted into HLS, so the subtitle menu cannot select them yet. The control itself is intact.
- Audio track selection inside a native source is not exposed; the server encodes the default audio track.
- Seeking relies on hls.js and on the encoder being ahead of the play position. A seek far beyond the encoded part waits for more segments.
- Hardware acceleration is not configured; encoding is software.
- The container image was not built or run in this session, so the Debian `mpv` and `ffmpeg` packages are recorded from the Dockerfile, not from a live container. The local proof used a Windows mpv build. The image package versions are not pinned in this slice; record the Debian package versions and their licenses when the image is built.
- A real Jellyfin or Plex MKV was not played in this session; the proof source is the built-in test pattern.
- The desktop repository, the Marquee vault, tags and releases were not changed. Nothing was pushed.
