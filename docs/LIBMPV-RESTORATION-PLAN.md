# libmpv restoration plan

Marquee Self-Hosted is a separate self-hosted multi-user product for a homelab. It is not a refactor of the Marquee desktop app. This document records slice 21: a plan, in plain words, for carrying libmpv into the self-hosted product. It writes no product code and changes no container.

## Scope status

No scope change has been approved for this plan. It is a read-only design document: it writes no product code and changes no container. Any HTML-only or browser-only direction is a suggestion, not an owner order, and no earlier message is treated as owner approval of a scope change. Native playback is not decided to be desktop-only; it stays an option under evaluation.

Nothing in this plan removes a capability. Browser playback, native playback and server transcode are all kept as possibilities until the owner decides.

## Desktop record, linked not copied

The canonical desktop facts live in the Marquee vault. Read them there:

- [[Marquee Project/Native decode feasibility]]: embedded libmpv removes MKV, HEVC and AC3 format-only failures; network failures stay blockers.
- [[Marquee Project/Release verification portable 0.209.0]]: the 0.209.0 portable zip omitted the libmpv runtime, a packaging gap, not a player defect.
- [[Marquee Project/Release 0.210.0 published]]: the 0.210.0 portable zip ships the libmpv DLLs under lib/.

These notes are the desktop canon. This document does not restate them as sibling canon and does not change them.

## Security shape kept

Every option below is judged against the recorded shape:

- The WebView is denied mpv plugin commands.
- Rust owns the mpv configuration.
- mpv receives only loopback URLs.

## Options compared

### Option 1: server-side native decode or transcode

What it is: the self-hosted server does the media work. A player process or a transcode pipeline runs on the server, reads the upstream through the existing media proxy, and sends the user a stream the browser can play.

How it fits the shape: the WebView only asks the server for a plan and receives a same-origin URL. Rust builds every mpv argument and config file. mpv opens a loopback URL served by the server's own media route, never the upstream URL, and never a header or token supplied by the browser.

Formats covered: libmpv decodes MKV, MPEG-TS, HEVC, MPEG-2, AC3 and EAC3, plus the browser-friendly MP4, WebM and HLS sources. A browser cannot display raw decoded frames, so native decode on the server must be paired with an encode or remux step to a browser-playable output such as HLS with H.264 and AAC. Formats that only need a remux cost less than formats that need a full transcode. Transcode covers any format FFmpeg can decode, at the cost of CPU.

Limits: CPU and memory per concurrent stream, one process per stream, per-user resource limits, and a delivery format decision.

### Option 2: companion desktop client using libmpv against the self-hosted server

What it is: users keep the web app for browsing and run a companion desktop client, built from the desktop player, that signs in to the self-hosted server and plays with libmpv locally.

How it fits the shape: on the client, Rust owns the mpv config and the WebView is kept out of mpv commands. The loopback rule is the hard part: if mpv receives the server URL directly, it is not a loopback URL. The companion would need a local relay that fetches from the server and hands mpv a loopback URL. That relay is new code and a new trust boundary.

Formats covered: everything libmpv decodes, natively, with no server transcode and low server CPU. The browser is not involved in playback.

Limits: every user must install and update a second app; it duplicates the desktop product; it adds a local relay and another auth path; and it does not help a browser-only user. It is the heaviest option for the homelab multi-user goal.

### Option 3: embedding libmpv in the container image

What it is: the runtime image installs libmpv and its codec libraries, so the server binary can load them.

How it fits the shape: this is packaging, not a delivery path. It changes nothing in the WebView. It only makes sense together with Option 1, where Rust owns the config and the loopback rule is enforced by the server's own URL builder.

Formats covered: the same decode coverage as Option 1. Alone it adds no way for a user to play anything.

Limits: image size, codec and license review, shared library pinning, and the 0.210.0 lesson that the runtime must actually ship with the binary.

## Non-binding recommendation

This is a recommendation only, clearly non-binding. It is not an owner decision and it approves no scope change.

Recommend Option 1, server-side native decode, with libmpv provided by Option 3's image packaging, and server transcode kept as fallback.

Reasons:

- One deployment serves every user and every browser, with no second app to install.
- It keeps the WebView out of mpv, keeps Rust as the only owner of mpv config, and keeps mpv on loopback URLs.
- It covers the desktop formats the browser cannot decode today, and transcode still covers anything else.
- Option 2 is a later optional client, not the primary path, because of the install burden and the extra local relay.

## Formats per option

| Format family | Server native decode (Option 1) | Companion client (Option 2) | Image only (Option 3) |
| --- | --- | --- | --- |
| MP4, H.264, AAC | Web path or remux | Native | No delivery |
| WebM, VP9, Opus | Web path or remux | Native | No delivery |
| HLS | hls.js or transcode | Native | No delivery |
| MKV | Native decode, then encode or remux | Native | No delivery |
| HEVC | Native decode, then encode | Native | No delivery |
| MPEG-2 | Native decode, then encode | Native | No delivery |
| AC3, EAC3 | Native decode, then encode to AAC | Native | No delivery |
| MPEG-TS | Native decode, then remux or encode | Native | No delivery |

## Must be verified before code

- libmpv loads in the Linux runtime image, and the pinned version and license are recorded.
- A headless player can decode without a display, and the encode or remux path produces a browser-playable stream.
- CPU cost per stream, and how many concurrent streams a homelab host can carry.
- Rust builds every mpv argument and config file, and the WebView can supply no mpv option.
- mpv opens only loopback URLs from the server's media route; a test proves non-loopback and traversal URLs are refused.
- One process per stream, with per-user isolation, resource limits and cleanup on stop.
- Per-user authorization on the stream URL, with no upstream token reaching the browser.
- The existing native-routed format table in `src-tauri/src/ext/format.rs` agrees with the new delivery decision.
- Seeking, subtitles, audio tracks and progress reporting work through the server path.
- The desktop facts above are rechecked in the Marquee vault before they are relied on for code.

## What remains open

- Whether the encode engine is mpv itself, FFmpeg, or both.
- The delivery format for transcoded output.
- Hardware acceleration in a homelab.
- Codec and license choices for the image.
- Whether a companion client is ever pursued as an optional path.
- A live playback test with a real media server; none was run in this slice.

## Boundaries kept

- No product code, command implementation or container change.
- No live playback test, no credential, no release, no tag and no push.
- No desktop repository or Marquee vault change.
- No secret value, personal server URL, em dash or emoji.
