# Frontend adaptation

Marquee Self-Hosted is a separate self-hosted, multi-user product for a homelab. It is not a refactor of the Marquee desktop app. Slice 7 copied the built desktop frontend into `dist` without its source. Slice 8 added per-user scoping and the tenant base on the server. This document records slice 9: the frontend source copied into this folder, the transport adapted from the desktop bridge to the server HTTP endpoint, the demo short circuits bypassed in web mode, and the image and media proxy path handling. The desktop UI is kept as designed. Nothing in this slice rebuilds the interface.

## What was copied

Copied read-only from the desktop repository `REPO_PLACEHOLDER\marquee` into this folder. No file in the desktop repository was edited, staged or committed by this slice.

- `src/`: 100 files, the complete Svelte 5 frontend source.
- `public/`: 16 files the built app serves, the native license texts and the preview HLS sample. The license page fetches `/licenses/native/...` and demo playback plans reference `/preview/hls/...`, so these files are part of the served frontend.
- `package.json` and `pnpm-lock.yaml`: adapted as described below, then installed here so the lockfile matches this folder.
- `vite.config.ts`, `svelte.config.js`, `tsconfig.json`, `index.html`: the build configuration.
- `VERSION`: new file in this folder containing `0.1.0`, matching the sibling server crate version. The desktop build reads its version from this file name.
- No Tauri desktop packaging configuration was copied. There is no `src-tauri/tauri.conf.json` for the frontend in this folder. The existing `src-tauri` folder in this repository is the sibling Rust server crate from slices 7 and 8, unchanged by this slice.
- No desktop `scripts/` folder was copied. The sibling `package.json` keeps only the `dev`, `build`, `check` and `preview` scripts. The desktop version sync, version bump, libmpv check, portable packaging, release manifest and Tauri scripts were left behind.

Package changes in `package.json`: the package name is `marquee-self-hosted` and the version is `0.1.0`. The `@tauri-apps/cli` dev dependency was removed because there is no desktop shell to build. The `@tauri-apps/api`, `@tauri-apps/plugin-dialog` and `@tauri-apps/plugin-updater` JavaScript packages stay, because copied UI code still imports them for the desktop-only branches listed below. They are never called in web mode.

Small copy-only adaptations in the copied configuration: `index.html` now has the title `Marquee Self-Hosted`. `vite.config.ts` drops the Tauri dev host and debug build switches and always minifies with esbuild and no sourcemaps. `.gitignore` now ignores `/node_modules/`.

One scrub was applied to copied source, the same scrub slice 7 applied to the built bundle: seven sample LAN addresses in demo data and Settings placeholders (`192.168.1.20` three times in `api.ts`, `192.168.1.30` twice in `api.ts`, and one of each in `SettingsPage.svelte`) became `127.0.0.1` loopback placeholders. No personal server address lives in this repository.

## The transport change

`src/lib/ipc.ts` is the one transport module.

- `isTauri()` still reports a real desktop shell (`__TAURI_INTERNALS__` on window). It is unchanged.
- `isWebBackend()` reports web mode: a browser window without the desktop shell.
- `hasBackend()` is true when either shell can answer commands. In a browser it is always true, which is the point for this deployment: the frontend is only ever served by the sibling server.
- `invokeCommand(command, args)` uses the Tauri bridge when a desktop shell is present. Otherwise it sends `POST /api/invoke` on the same origin with a JSON body of `{ command, args }`. The server answers with the command result as JSON, or with the shared error envelope (`code`, `message`, `diagnosticsId`, optional `retryAfterSec` and `externalUrl`) and a matching HTTP status. The transport throws that envelope unchanged, and `src/lib/api.ts` normalizes it to the existing `ApiCallError` through the unchanged `normalizeError` path. Two error codes were added to the TypeScript `ApiErrorCode` union to match the server: `NOT_IMPLEMENTED` and `UNAUTHORIZED`.
- If the server cannot be reached, or answers without a usable envelope, the transport throws an `INTERNAL` envelope with diagnostics id `web-transport` and a plain message. A missing backend therefore looks like an error, never like data.
- No credential is sent by the frontend. The front proxy signs the user in and adds its proof before the request reaches the app server, and the app server still requires that proof on every request, static files included. The frontend code adds no header and holds no secret.
- `src/lib/api.ts` routes its central `call()` through `invokeCommand` and no longer imports the Tauri `invoke` directly.

The sibling server implements `app_info`, `bootstrap`, `settings_get`, `settings_update`, `library_list`, `continue_list` and `history_list`. Every other command returns `NOT_IMPLEMENTED` with HTTP 501. In web mode the frontend now surfaces that answer in the existing error states. It is not hidden, converted to demo data, or reported as success.

## Demo short circuit handling

The desktop frontend has two different demo mechanisms. They are handled differently, on purpose.

The first mechanism is the browser preview short circuit: when not in Tauri, dozens of exported functions in `src/lib/api.ts` returned demo data, preview errors, or no-ops without ever calling a backend. Those must not mask a real backend in web mode. All 65 `!isTauri()` guards in `api.ts` now read `!hasBackend()`, so in a browser every one of those functions calls the server through `POST /api/invoke` and the answer, including `NOT_IMPLEMENTED`, reaches the UI. Two related guards were extra careful:

- `getAppInfo()` in `api.ts` used to return preview app info on any failure. In web mode a failure now propagates as an error. The preview fallback remains only when there is no backend at all.
- `withDemo()` still honours the explicit user demo catalogue choice and still falls back to the demo catalogue when the backend itself answers `NO_TMDB_KEY`. Both happen after the backend has been called and are labelled demo data in the interface, so neither hides a missing backend. A `NOT_IMPLEMENTED` answer is never converted to demo data.

Component guards that skipped the backend in the browser were switched the same way, from the desktop test to the backend test, in `DetailView.svelte`, `PstreamStreams.svelte`, `PlexLibrary.svelte`, `PlexDetail.svelte`, `ExtensionsPage.svelte` (data actions only), `SettingsPage.svelte` (server actions and the image cache stat only), `offer-actions.ts`, `pstream.ts` and `stremio.ts`. In `SettingsPage.svelte` the preview-only server state switchers no longer show in web mode, and the Jellyfin, Plex and TMDB key notes now say the token or key is stored by Marquee rather than naming a desktop credential store.

In `src/lib/state/app.svelte.ts`, a failed bootstrap in web mode now announces the server failure on screen. The app still falls back to the labelled demo catalogue so the page is not blank, but the notice says the server could not be reached and repeats the error.

The second mechanism stays, because it is designed product behaviour rather than a preview shortcut: demo mode reported by the backend itself. When the server has no TMDB key, `bootstrap` reports demo mode, the interface labels itself `Demo catalogue`, and catalogue reads use the local demo catalogue exactly as the desktop app does with no key stored. The user can also switch to the demo catalogue explicitly from the designed buttons. A built-in public-domain title detail also stays local, because that record is built into the frontend and is not backend data.

Genuinely desktop-only capability still checks `isTauri()` and is unchanged: window controls, the native player event listeners in `src/lib/player/native.svelte.ts`, the file picker for `.mqx` and Aether pack files in `ExtensionsPage.svelte`, and the signed update check in `SettingsPage.svelte`. Those controls stay hidden or disabled in web mode with the existing reasons. Small copy corrections were made where web wording named the desktop credential store or a loopback proxy: the Plex and Jellyfin setup notes, the Settings token and key notes, the About panel, and the Help limits list now describe storage by Marquee and say the server implements commands slice by slice.

## Image and media proxy paths

`src/lib/images.ts` now resolves TMDB images through `invokeCommand` instead of the Tauri bridge. In the desktop shell the cached file path still goes through `convertFileSrc`. In web mode only usable web addresses are accepted from the resolve result: an `http://` or `https://` URL, or a root-relative same-origin path. A loopback URL is rewritten to the same origin. A local filesystem path has no web route yet, so resolution falls back to the original TMDB URL, which is the existing cache-failure behaviour. Demo artwork is never substituted. `imageCacheStats()` calls the server in web mode, so the Settings image cache panel shows its existing unavailable state until the server implements that command.

Playback plans returned by `player_source`, `media_playback_plan`, `extension_plan` and `stremio_addon_plan` pass through a same-origin rewrite in `src/lib/api.ts` (`sameOriginPlan`): a plan URL, variant URL or subtitle URL on `127.0.0.1`, `localhost` or `::1` becomes a path on the page origin in web mode. The preview sample paths the frontend builds itself were already same-origin relative paths. The media proxy route on the server is later work and is not part of this slice; this change only stops the browser being sent to the viewer's own loopback address.

## Verification actually run

Run from `REPO_PLACEHOLDER` in this session, with Node v26.12.1 and pnpm 10.34.9:

- `pnpm install`: exit code 0. Dependencies installed from the local pnpm store, 0 packages downloaded. pnpm reported one ignored build script for esbuild, which does not affect the build below.
- `pnpm check`: exit code 0. Output summary: `svelte-check found 0 errors and 0 warnings`, then `tsc --noEmit` passed.
- `pnpm build`: exit code 0. Output summary: `tsc --noEmit` passed, then Vite transformed 260 modules and built in 4.87s. Vite warned that two chunks are larger than 500 kB after minification, which is the same warning shape as the desktop build. The rebuilt `dist` contains `index.html` with the title `Marquee Self-Hosted`, the hashed JS and CSS assets, the font assets, the license texts and the preview HLS sample.
- Live smoke against the already built sibling server binary with a temporary data folder and ephemeral process-only secrets: `bootstrap` through the front proxy proof returned HTTP 200 with the settings payload, the adapted `index.html` was served with the new title, and the unimplemented `catalog_home` command returned HTTP 501. The smoke data folder was removed afterwards. No secret value is recorded here.

Source review for this slice: of the 100 copied `src` files, 83 are byte-identical to the desktop source. The 17 changed files are `lib/api.ts`, `lib/images.ts`, `lib/ipc.ts`, `lib/pstream.ts`, `lib/stremio.ts`, `lib/player/native.svelte.ts`, `lib/state/app.svelte.ts`, `lib/state/offer-actions.ts`, `lib/components/DetailView.svelte`, `lib/components/ExtensionsPage.svelte`, `lib/components/HelpPage.svelte`, `lib/components/JellyfinDetail.svelte`, `lib/components/JellyfinLibrary.svelte`, `lib/components/PlexDetail.svelte`, `lib/components/PlexLibrary.svelte`, `lib/components/PstreamStreams.svelte` and `lib/components/SettingsPage.svelte`.

## What remains

- Most desktop commands are not implemented on the server yet and now surface their honest `NOT_IMPLEMENTED` error in the web interface: catalog reads, search, calendar, title and season detail, library writes, progress writes, history clear, playback plans, media server management, extensions, Stremio addons, TMDB key commands, image cache commands, the native player and the updater commands.
- Media proxy routes, image cache serving routes and playback proxy URLs on the server are later work. Until they exist, cached image paths fall back to TMDB URLs and rewritten proxy paths have no route.
- The file picker, the native mpv player and signed update checks remain desktop app capability. In web mode they stay hidden or disabled with a stated reason. A browser file upload flow for packages is later work, not designed here.
- Secret store names are still keyed by server id rather than by user, proxy sessions are still keyed by server id, and extension logs are not tenant-scoped. Those are server limits from slice 8 and are unchanged here.
- No browser walkthrough screenshot pass was run in this slice. Verification is the type check, the production build, the built bundle contents, and the live HTTP smoke described above. A click-through of every page against a running server with a configured TMDB key is later work.
- No Rust backend code changed in this slice. No release, tag or publish was made, and nothing was pushed.

## Boundaries kept

- No file in the desktop repository was changed. The desktop repository still sits at its previous commit with only its pre-existing untracked extension files.
- No push, tag, release or `marquee-releases` change was made.
- No em dash characters and no emoji were added to code, docs or copy in this slice.
- No secret value, credential or personal server address was written into any file, log, note or message by this slice.
