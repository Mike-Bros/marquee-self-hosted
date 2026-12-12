# Third-party notices

Marquee Self-Hosted is built from Rust crates and npm packages, and it embeds
two font families. This file records the direct dependencies and the terms that
travel with them. Versions come from `src-tauri/Cargo.lock` and
`pnpm-lock.yaml`; the lock files pin the full transitive tree.

No covered work is offered for sale here. Each component keeps its own upstream
license and copyright. The license text for a component is available from its
upstream repository or package.

## Rust crates

Direct dependencies from `src-tauri/Cargo.toml`.

| Crate | Version | License |
|---|---|---|
| axum | 0.8.9 | MIT |
| base64 | 0.22.1 | MIT OR Apache-2.0 |
| futures-util | 0.3.34 | MIT OR Apache-2.0 |
| getrandom | 0.2.17 | MIT OR Apache-2.0 |
| hex | 0.4.3 | MIT OR Apache-2.0 |
| hmac | 0.12.1 | MIT OR Apache-2.0 |
| image | 0.25.10 | MIT OR Apache-2.0 |
| reqwest | 0.12.28 | MIT OR Apache-2.0 |
| roxmltree | 0.20.0 | MIT OR Apache-2.0 |
| rquickjs | 0.8.1 | MIT |
| rusqlite | 0.41.1 | MIT |
| scraper | 0.20.0 | ISC |
| serde | 1.0.230 | MIT OR Apache-2.0 |
| serde_json | 1.0.157 | MIT OR Apache-2.0 |
| sha2 | 0.10.9 | MIT OR Apache-2.0 |
| thiserror | 2.0.21 | MIT OR Apache-2.0 |
| tokio | 1.54.1 | MIT |
| tracing | 0.1.44 | MIT |
| tracing-subscriber | 0.3.23 | MIT |
| url | 2.5.9 | MIT OR Apache-2.0 |
| zip | 9.9.0 | MIT |

`tower` 0.5.3 (MIT) is a test-only dependency.

`rusqlite` is built with its `bundled` feature, which compiles SQLite into the
server binary. SQLite is in the public domain. See
https://www.sqlite.org/copyright.html.

The HTTP client uses rustls rather than the platform TLS stack. The
certificate roots and TLS crates are transitive dependencies pinned in
`Cargo.lock`.

## npm packages

Direct dependencies and dev dependencies from `package.json`.

| Package | Version | License |
|---|---|---|
| @tauri-apps/api | 2.12.5 | Apache-2.0 OR MIT |
| @tauri-apps/plugin-dialog | 2.8.4 | MIT OR Apache-2.0 |
| @tauri-apps/plugin-updater | 2.14.1 | MIT OR Apache-2.0 |
| hls.js | 1.7.4 | Apache-2.0 |
| @sveltejs/vite-plugin-svelte | 5.1.1 | MIT |
| @tailwindcss/vite | 4.3.5 | MIT |
| svelte | 5.59.1 | MIT |
| svelte-check | 4.7.8 | MIT |
| tailwindcss | 4.3.5 | MIT |
| typescript | 5.9.3 | Apache-2.0 |
| vite | 6.4.6 | MIT |

The Tauri JavaScript packages are listed because the adapted frontend imports
them. The web build has no Tauri shell.

## Fonts

| Font | License | License file |
|---|---|---|
| Fraunces | SIL Open Font License 1.1 | `src/assets/fonts/OFL-Fraunces.txt` |
| Inter | SIL Open Font License 1.1 | `src/assets/fonts/OFL-Inter.txt` |

The fonts are bundled, so no runtime font fetch is needed.

## Runtime tools not bundled

Native playback can start `mpv` and `ffmpeg` from the server host. This
repository does not distribute those binaries; the deployment provides them,
and their own upstream licenses apply. Set `MARQUEE_MPV_BIN` and
`MARQUEE_FFMPEG_BIN` to choose them. Without them, native playback is
unavailable and the browser player paths still work.

## Embedded extension files

The extension files under `extensions/` are part of this project, not
third-party packages. User-installed extensions keep their own terms.

## Updating this file

When a direct dependency changes, update its row from the lock file and the
package metadata. Do not add a version, hash or license claim that was not read
from the resolved dependency.
