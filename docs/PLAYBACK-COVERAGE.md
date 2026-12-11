# Playback coverage: what plays in web mode today

Marquee Self-Hosted is a separate self-hosted multi-user product for a homelab. It is not a refactor of the Marquee desktop app. This document records slice 20: a truth correction about playback in the web deployment. No playback command was implemented or changed by this slice. Every line reference below was read in this session.

Update 2026-12-10: the server native path is now implemented. MKV and other native-routed formats are decoded by the server mpv player and delivered as HLS. The built-in `builtin:native-sample` MKV test pattern plays end to end in web mode. See `docs/LIBMPV-NATIVE-PLAYBACK.md` for what was wired, the security shape, the browser check and the remaining limits. The slice 20 line references below were read before that change and may have shifted.

Code folder: `REPO_PLACEHOLDER`

## What plays today

Only the built-in public-domain MP4 entries play end to end in web mode, plus the built-in native test pattern through the server native path described below.

- The web server implements the playback plan command, `player_source`, and the owner-checked stop command `player_native_close`. `player_source` resolves a title id through the copied core and the caller's own quality setting. The WebView never supplies a URL.
- The built-in sources are three MP4 records plus one native MKV test pattern. The three MP4 records each carry one variant with the web decoder. An unknown title id is rejected, so no other title gets a plan from this command.
- The frontend mirrors the same three MP4 entries with the web decoder in `src/lib/player/sources.ts:12-88` (for example the first entry at lines 17-26).

A current test proves the boundary from the other side: `player_source` is no longer the unimplemented example. The unimplemented-command test now uses `media_playback_plan` (`src-tauri/src/server/mod.rs:451-465`, the command at line 457), and `docs/COMMAND-COVERAGE-2.md` and `docs/COMMAND-COVERAGE-3.md` were corrected in this slice to stop listing `player_source` as unimplemented.

## What the browser can decode

The player page already has the browser side for three shapes of stream:

- Direct files through the video element: the video tag sets its source from the chosen variant for every non-HLS plan at `src/lib/components/Player.svelte:3888-3892`. MP4 is the shape that reaches it today; a WebM plan would take the same path if a server command produced one.
- HLS through hls.js: the library is loaded on demand at `src/lib/components/Player.svelte:823-832`, attached to the video element at `src/lib/components/Player.svelte:1037-1057` and started with `loadSource` and `attachMedia` at `src/lib/components/Player.svelte:1100-1101`. The effect that drives it only runs for an HLS plan at `src/lib/components/Player.svelte:3710-3714`.
- The server-side routing rule agrees: `decoder_for` in `src-tauri/src/ext/format.rs:38-52` returns the web decoder for everything it does not route to native (line 51), which in practice means HLS, MP4 and WebM containers with browser-friendly codecs such as H264 and AAC (the web outcome is asserted at `src-tauri/src/ext/format.rs:281-284` and `src-tauri/src/ext/format.rs:305-312`).

Browser codec support still varies by browser and operating system. The routing rule decides web or native from the sniffed container and codecs; it does not guarantee that a given browser can decode every web-routed stream.

## Browser compatible in theory, blocked by a missing command

The browser side above is not the limiting factor for most sources. The limiting factor is that no implemented server command produces a plan for them. Dispatch ends in a catch-all that answers the structured `NOT_IMPLEMENTED` error at `src-tauri/src/server/dispatch.rs:76`, and the match arm list at `src-tauri/src/server/dispatch.rs:56-77` contains `player_source` as the only playback command.

The frontend already calls the missing commands, so in web mode these calls answer `NOT_IMPLEMENTED` today:

- Media server playback: `media_playback_plan` (`src/lib/api.ts:1917`), `media_transcode_stop` (`src/lib/api.ts:1934`) and `media_progress_set` (`src/lib/api.ts:1951`). This includes HLS transcoding: hls.js can play an HLS playlist, but with `media_playback_plan` missing, no server command builds the HLS plan for a Jellyfin or Plex item in web mode.
- Opening a plan in the browser player: `player_source_open` (`src/lib/api.ts:2061`).
- Extension and addon plans: `extension_plan` (`src/lib/api.ts:2607`) and `stremio_addon_plan` (`src/lib/api.ts:2953`), plus the extension management commands `extension_list` (`src/lib/api.ts:2235`) and `extension_install` (`src/lib/api.ts:2255`).
- Media server management: `media_server_list` (`src/lib/api.ts:2098`), `media_server_add` (`src/lib/api.ts:2105`), `media_server_test` (`src/lib/api.ts:2176`), `media_server_remove` (`src/lib/api.ts:2189`), `media_server_open` (`src/lib/api.ts:2221`) and `media_server_browse` (`src/lib/api.ts:2228`).

So an HLS stream, a WebM file or an MP4 direct-play file from a media server or an extension is theoretically browser compatible, and blocked today only because the command that would build its plan does not exist on the web server.

## Native only

Some formats are routed away from the browser on purpose. `decoder_for` at `src-tauri/src/ext/format.rs:38-52` returns the native decoder for:

- MKV: the MKV playback kind at lines 39-41, and the `mkv` container at lines 42-44.
- MPEG-TS: the `mpegts` container at lines 42-44.
- HEVC and MPEG-2 video: lines 45-47.
- AC3 and EAC3 audio: lines 48-50.

A native-routed source is decoded by the server mpv player in one process, encoded to HLS with H.264 and AAC, and delivered to the existing hls.js player. The browser plan carries only a same-origin playlist path. Rust writes every mpv option, mpv reads only a loopback input URL with a per-session token, and the playlist and segment routes require the same signed-in Remote-User that owns the session. The original slice 20 state, before this path existed, was that native open and command calls had no dispatch arm and the server had no mpv dependency. That state is kept here as history: native-routed formats could not play in web mode then. The new path and its limits are recorded in `docs/LIBMPV-NATIVE-PLAYBACK.md`.

## Why the test-only packs cannot be used through the web API today

Ten manually copied pack files in the sibling `extensions` folder are local testing only, untracked in git and not shipped. Eight are pack JSON files: `aether-source-pack.json` declares `hls` at line 16, `aniflow-pack.json` at line 13, `anikoto-pack.json` at line 18, `hianime-pack.json` at line 16, `vidcore-pack.json` at line 14 and `vixsrc-pack.json` at line 14; `cno-pack.json` declares `mp4` at line 15; `youplex-pack.json` declares `mp4` and `hls` at lines 19-20. The other two are `youplex-source.js` and `build-youplex-pack.ps1`. A search of those eight JSON files in this session found no MKV or HEVC manifest, so the test-only set is mostly HLS sources plus MP4 sources.

Those packs cannot currently be installed, listed or planned through the web API, for three distinct missing-command reasons:

- Installation and listing need `extension_install` (`src/lib/api.ts:2255`) and `extension_list` (`src/lib/api.ts:2235`), neither of which dispatch implements.
- Turning a pack result into a playable plan needs `extension_plan` (`src/lib/api.ts:2607`), also not implemented.
- Even if a pack returned an HLS master, the browser could play it only through an HLS plan, and no implemented command builds one (see the missing `media_playback_plan` and `extension_plan` above).

The packs themselves are not broken by this finding. They were validated as files in slice 19 (recorded in the sibling vault note for extension packs). They are simply unreachable from the web API until the extension commands exist.

## What remains unverified

Not verified in this session, and not claimed here:

- Any live media server playback, browsing, direct play, HLS transcoding or progress reporting. No media server was contacted; the relevant commands answer `NOT_IMPLEMENTED` by code reading at `src-tauri/src/server/dispatch.rs:56-77`.
- Any live extension pack resolution. No pack was installed or run through the web API, for the reasons above.
- Live TMDB-backed catalogue paths. No real TMDB key is configured in this session, so nothing here proves browse, search or calendar against live TMDB data.
- Playback in a real browser in this session. The browser decoding statements above are code evidence from `src/lib/components/Player.svelte` and `src-tauri/src/ext/format.rs`, not a fresh click-through. The earlier slice 18 browser check recorded in the sibling vault observed the built-in MP4 entry playing through a proof-injecting proxy; that result belongs to that slice and was not repeated here.
- Whether a given browser decodes a given web-routed codec. That depends on the browser and operating system in front of the user.

## Boundaries kept

- No command was implemented, no media server or extension live test was run, no proxy route or container was changed, and no feature or check was weakened to make this document true.
- No file in the desktop repository was changed, nothing was pushed, and no release or tag was made.
- No secret value, credential or personal server URL is in this document.
- No em dash and no emoji were added.
