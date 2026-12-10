# Frontend polish

This document records slice 14, the frontend fixes for the findings from the slice 13 browser verification pass (`docs/BROWSER-VERIFICATION.md`). Only frontend files changed. No Rust server code changed, no server command was implemented, and no media server was added. The `catalog_browse` and `player_source` server commands remain separate work.

## Findings and fixes

### 1. Desktop window controls in the web build

Finding: the minimize, maximize and close buttons rendered in the web build and did nothing, with no stated reason.

Fix: `src/lib/components/WindowControls.svelte` now renders the controls only when `isTauri()` is true. In the web build and in the no-backend preview the buttons are hidden. The Tauri desktop build keeps the existing controls and behaviour unchanged.

### 2. Browse error blamed the connection for a not-implemented command

Finding: the browse page error ended with "Check your connection or change the region and filters" even when the server answered `NOT_IMPLEMENTED` for `catalog_browse`.

Fix: `src/lib/components/BrowsePage.svelte` now records the error code through `apiErrorCode`. When the code is `NOT_IMPLEMENTED`, the notice title is "Not implemented on the server" and the body keeps the server message and adds "This is not a connection problem, and no demo catalogue was substituted for this request." The demo catalogue secondary action is not offered for this state. Other errors keep the previous connection wording. The state was not turned into demo data.

### 3. Settings copy described desktop storage

Finding: Settings said "Region is saved on this device" and "Their state comes from Windows Credential Manager". In this product the region is saved per user on the server and the secret store is the server-side encrypted store.

Fix: `src/lib/components/SettingsPage.svelte` chooses the wording by build. The Tauri desktop build keeps the original wording. The web server build now says "Region is saved per user on the server" and "Their state comes from the server-side encrypted secret store and the saved server rows, not from this list." The no-backend preview says the region is not saved in the preview and drops the device-store claim.

### 4. Settings listed native playback libraries that are not in this build

Finding: the Settings data and attribution area listed the desktop native playback libraries mpv, FFmpeg, libmpv-wrapper and tauri-plugin-libmpv. Those components do not exist in the headless server build.

Fix: in `src/lib/components/SettingsPage.svelte` the `ThirdPartyLicenses` list now renders only on the Tauri desktop build. In the web build the same panel says playback runs in the browser and that desktop native playback components are not part of this build, so they are not listed. The desktop component and its list are unchanged.

### 5. Restoring demo sources wrote sample values into real settings

Finding: "Use the demo catalogue" restored the demo subscriptions and `localServers: ["plex"]` and persisted them through `settings_update` into the stored user settings on the server.

Fix: `restoreDemoSources` in `src/lib/state/app.svelte.ts` now branches on the build. In web mode (and the no-backend preview) it sets the demo sources only in local state, enters the labelled demo catalogue state through `useDemoCatalogue`, announces "Demo sources restored locally. Your saved settings were not changed.", and returns without calling `settings_update`. The Tauri desktop build keeps the previous persist behaviour. The same local-only rule was applied to `previewFirstRun`, the other preview action that wrote empty source lists through `settings_update`: in web mode it now previews locally and leaves saved settings unchanged, while the desktop path is unchanged. Designed explicit writes still work: region, default quality, onboarding state and the subscription and local-server toggles still call `settings_update` exactly as before. `src/lib/components/FirstRun.svelte` also carries the matching note in web mode: demo sources stay in the browser session only and are not written to server settings. The desktop note is unchanged.

## Files changed

- `src/lib/components/WindowControls.svelte`
- `src/lib/components/BrowsePage.svelte`
- `src/lib/components/SettingsPage.svelte`
- `src/lib/components/FirstRun.svelte`
- `src/lib/state/app.svelte.ts`
- `dist/index.html` and the rebuilt hashed assets under `dist/assets/` from `pnpm build`
- `docs/FRONTEND-POLISH.md` (this document)

No file under `src-tauri/` changed. The rebuilt `dist` output is committed because the sibling server serves the `dist` folder, following the frontend adaptation slice.

## Commands run and results

All commands ran from the sibling root `REPO_PLACEHOLDER` in this session.

- `pnpm check` exit 0. Output summary: `svelte-check found 0 errors and 0 warnings`, then `tsc --noEmit` passed.
- `pnpm build` exit 0. Output summary: `tsc --noEmit` passed, `vite build` transformed 260 modules and built in 6.75s. Vite printed the existing chunk-size warning for the large index and hls chunks. That warning predates this slice and was not changed.
- Frontend tests: none were run because the project has no test command. `package.json` scripts are only `dev`, `build`, `check` and `preview`, and there are no test or spec files. No test pass is claimed.

## Browser check

A browser check ran in this session through a local proof-injecting proxy, like slice 13. The existing server binary was reused because no Rust code changed. The server listened on `127.0.0.1:18814` and the proxy on `127.0.0.1:18815`, injecting the proxy proof header and a `Remote-User` value. Both secrets were generated inside the shell process and never written to a file, log or message. The application proof middleware was not changed: a direct request to the app port returned HTTP 401 and the same request through the proxy returned `{"status":"ok"}`.

What was observed in the browser panel:

- First run: the web demo note ("Demo sources stay in this browser session only...") is shown, and no minimize, maximize or close window buttons are present in the page elements. Screenshot: `.openchamber/screenshots/slice14-first-run-2026-12-10T20-14-26-543.jpg`.
- Demo action: clicking "Use the demo catalogue" entered the labelled demo catalogue and announced "Demo sources restored locally. Your saved settings were not changed." A `settings_get` call through the proxy afterwards still returned empty `subscribedProviders` and empty `localServers` on the fresh data folder, so no sample values reached the server settings.
- Movies browse: in a fresh tab the catalogue area showed "Not implemented on the server" with "That command is not implemented in the headless server yet. This is not a connection problem, and no demo catalogue was substituted for this request." Screenshot: `.openchamber/screenshots/slice14-movies-not-implemented-2026-12-10T20-14-47-003.jpg`.
- Settings: the rendered text contains "Region is saved per user on the server", "server-side encrypted secret store", and the browser playback note for third-party licenses. It does not contain "Region is saved on this device", "Windows Credential Manager", "FFmpeg" or "tauri-plugin-libmpv". Screenshot: `.openchamber/screenshots/slice14-settings-2026-12-10T20-14-58-601.jpg`.
- Explicit write still works: changing the region to United Kingdom in Settings wrote through `settings_update`, and `settings_get` through the proxy returned `"region":"GB"` with subscriptions and local servers still empty. So designed settings writes were not weakened by the demo fix.

Cleanup: both browser tabs were closed, the server and proxy processes were stopped by their recorded process ids, ports 18814 and 18815 were confirmed free, the temporary proxy script, logs and data folder outside the repository were deleted, and no server process remains. The screenshots under `.openchamber/screenshots` are local evidence and were not committed.

## What remains

- `catalog_browse` and `player_source` are still not implemented on the server. This slice only made the frontend say so correctly. Those commands and any real media server are separate work.
- The Tauri desktop build was not run in this slice. Desktop behaviour is preserved by branching on `isTauri()`, but the desktop paths were verified by reading the code and by `pnpm check` and `pnpm build`, not by clicking through a desktop window.
- Explicit source toggles still persist the whole shown subscription and local-server arrays by design. The demo restore and first-run preview actions no longer write sample values, but a user who explicitly toggles sources while the local demo sources are shown will save the shown arrays. Treat an explicit toggle as a real settings write.
- There is still no frontend test suite. Future frontend slices should add one if the lead decides the cost is worth it.
- Media proxy routes were not exercised in this slice because no real media server was available, same as slice 13.
