# Browser verification pass

This document records slice 13, a browser verification pass over the headless server and the adapted web frontend. It is verification and documentation only: no product code, frontend, route or container change was made. It lists exactly what was exercised, the screenshots, what passed, what failed, the console output, the honest-gap findings and what remains unverified.

No secret value, credential or personal server address is recorded here. The deployment secrets used for this run were generated inside the shell process and never written to a file, log or message.

## How the run was set up

- Repository state: branch `main` at `fae3b84` (slice 12, media proxy routes), one commit ahead of `origin/main`. No push was made.
- Server binary rebuilt at that commit: `cargo build --manifest-path src-tauri/Cargo.toml --bin marquee-self-hosted-server` (exit 0).
- Server environment for this run only: `MARQUEE_BIND_ADDR=127.0.0.1:18787`, `MARQUEE_DATA_DIR` a temporary folder outside the repository, `MARQUEE_DIST_DIR` the repository `dist` folder, `FRONT_PROXY_SHARED_SECRET` and `APP_SECRET_KEY` generated fresh in the shell process. The temporary data folder held the database, the image cache and the encrypted secret store, and was deleted after the run.
- Front proxy stand-in: a minimal Node `http` proxy on `127.0.0.1:18790` forwarded every request to `127.0.0.1:18787` and injected `x-marquee-proxy-proof` and `Remote-User: browser-verify`. It is verification scaffolding only, kept outside the product tree. The application's proof middleware was not changed and no bypass was added.
- Proof that the middleware was not bypassed: a direct request to `http://127.0.0.1:18787/healthz` without proof returned HTTP 401, while the same request through the proxy returned `{"status":"ok"}`.
- Browser: the OpenChamber browser panel (`openchamber_web`: `browser.open`, `browser.snapshot`, `browser.click`, `browser.type`, `browser.select`, `browser.press`, `browser.capture`). Every page load and every click went through the proxy.

## Pages and interactions exercised

| Page | Route | Interaction | Result | Screenshot |
| --- | --- | --- | --- | --- |
| First run | `#/home` | Clicked "Use the demo catalogue" | Entered the demo catalogue and restored demo sources | none |
| Home | `#/home` | Read the page, opened the Ctrl K palette, searched "dune" | Local demo search returned Dune and Dune: Part Two | `.openchamber/screenshots/home-2026-12-10T19-56-57-151.jpg` |
| Search | `#/search?q=search` | Opened through the palette action "Open full search", typed "breaking" and submitted | Breaking Bad returned by the local demo search | `.openchamber/screenshots/search-2026-12-10T19-59-44-152.jpg` |
| Title detail | `#/detail/breaking-bad` | Opened the Breaking Bad result, read the page | Detail, progress, episodes and disabled Play actions rendered | `.openchamber/screenshots/detail-2026-12-10T20-00-32-077.jpg` |
| Season | same page, episodes section | Clicked the season tab S2 | Season 2 with 13 episodes replaced season 5 | `.openchamber/screenshots/season-2026-12-10T20-00-39-148.jpg` |
| Settings | `#/settings` | Clicked "Sign in with Plex", changed the region from United States to United Kingdom | Plex click showed an honest not-implemented notice; the region change saved (see below) | `.openchamber/screenshots/settings-2026-12-10T20-00-51-372.jpg` |
| Library | `#/my-list` | Opened My List | 6 demo titles listed, labelled as a demo list | `.openchamber/screenshots/library-2026-12-10T20-01-31-348.jpg` |
| Player entry | `#/watch/builtin%3Anight-of-the-living-dead-1968` | Clicked "Play Night of the Living Dead in Marquee" on Home | "Playback unavailable" with the honest server reason | `.openchamber/screenshots/player-2026-12-10T20-01-48-416.jpg` |
| Browse | `#/movies` | Opened Movies | Filters rendered; the catalogue area showed the not-implemented error | `.openchamber/screenshots/movies-2026-12-10T20-02-20-328.jpg` |

Additional routes opened for the console and copy scan, without screenshots: `#/history`, `#/calendar`, `#/extensions`, `#/help`.

The region write was checked end to end: after the change the page announced "Region set to GB", and a `settings_get` call through the proxy returned `"region":"GB"`. That is a real stored write, not a UI-only change.

## What passed

- The static shell and its assets load through the proxy: every route rendered, with no console errors and no page errors.
- The front proxy proof requirement holds: the app port refuses a request without proof (HTTP 401) and the proxy path succeeds.
- Implemented server commands work through the UI: `bootstrap`, `settings_get`, `settings_update`, `library_list`, `history_list` and `continue_list` (the Home, Library, History and Settings pages read and wrote real server data).
- Unimplemented commands are shown honestly, not hidden and not faked:
  - Plex sign in: "Could not read media servers. That command is not implemented in the headless server yet."
  - Player entry: "Playback unavailable" and "That command is not implemented in the headless server yet."
  - Movies browse: "The catalogue could not load" and "That command is not implemented in the headless server yet."
- Demo data is labelled where it is used: "Demo catalogue" on Home, Search, Detail, Library and Browse, with the line that artwork and progress are sample data.
- Disabled actions state a reason: the episode Play buttons read "No source package is enabled.", and the Settings theme options read "Not in v1."
- No emoji in rendered app chrome and no em dash in rendered copy across the nine routes scanned. The palette footer shows arrow characters (up and down) as keyboard hints; those are not emoji.

## Console errors and page errors

None. The browser error log was empty on all nine routes (home, search, detail, settings, library, history, calendar, extensions, help) and after the Plex sign-in click and the player entry. No page error dialog appeared.

## Findings for later slices

These are recorded, not fixed in this slice:

1. The built-in public-domain player entry cannot play in web mode. `player_source` is not implemented on the server, so even the built-in Night of the Living Dead entry ends in the not-implemented state. The frontend already has a local playback plan for the no-backend preview; the server side is the gap.
2. The Movies and Shows browse pages depend on `catalog_browse`, which is not implemented, so their catalogue area is an error while the filters still render. The error text adds "Check your connection", which points at the wrong cause for a not-implemented command.
3. The desktop window controls (minimize, maximize, close) are rendered in the web build and are no-ops, with no stated reason. In web mode they should be hidden or explain that they do nothing.
4. Settings copy still describes desktop storage: "Their state comes from Windows Credential Manager" and "Region is saved on this device". On the self-hosted server the secret store is the server-side encrypted store and the region is saved per user on the server.
5. The Settings data and attribution section lists native playback libraries (mpv, FFmpeg, tauri-plugin-libmpv) that do not exist in the headless server build.
6. Restoring demo sources persists demo values into the stored user settings: after "Use the demo catalogue", `settings_get` returned the seven demo subscriptions and `localServers: ["plex"]` on the fresh data directory. The demo action writes sample values into real settings.
7. The media proxy routes under `/media` were not exercised because no real media server was available in this run.

## What remains unverified

- A live TMDB catalogue (no TMDB key was configured; the demo catalogue was the intended state for this run).
- Playback of any kind, including the media proxy routes, without a real media server.
- Multi-user isolation in the browser (one subject, `browser-verify`, was used).
- The container image and compose deployment (covered by earlier slices, not re-run here).
- Any browser other than the OpenChamber browser panel.

## Cleanup

The server and the proxy were stopped at the end of the run, the temporary data folder (database, image cache, secret store) was deleted, and no background process was left running. The screenshots under `.openchamber/screenshots` are local evidence and were not committed.
