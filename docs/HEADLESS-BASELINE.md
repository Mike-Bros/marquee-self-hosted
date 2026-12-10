# Headless server baseline

Marquee Self-Hosted is a separate self-hosted, multi-user product for a homelab. It is not a refactor of the Marquee desktop app. This document records slice 7, the headless server baseline, in plain words: what was copied from the desktop repository, what was swapped for the server, what remains to do, and the exact verification commands that were run.

No secret value, credential, token or personal server address is recorded in this document. Deployment secrets are supplied through environment variables at run time only.

## What was copied

Source copies were made read-only from the desktop repository into this folder. No file in the desktop repository was edited, staged or committed.

- Core Rust modules: 61 files copied into `src-tauri/src`, keeping the same module paths as the desktop crate. This covers `db`, `tmdb`, `jellyfin`, `plex`, `stremio`, `anilist`, `ext` (including `ext/pstream_proxy.rs`), `availability`, `browse.rs`, `calendar.rs`, `domain.rs`, `player.rs`, `error.rs`, `media_server_url.rs`, `image_cache.rs`, `proxy.rs`, `state.rs`, `security` and `storage_crypto.rs`. The desktop `commands` folder (15 files) and the desktop `lib.rs` and `main.rs` were not copied, because they are the Tauri desktop shell.
- Database migrations: 8 files copied into `src-tauri/migrations` (0001 to 0008), unchanged. No new migration was added in this slice, because the baseline does not persist users yet.
- Test fixtures used by the copied core tests: 2 files in `src-tauri/tests/fixtures`.
- Extension data files that the copied core embeds at compile time: 8 files under `extensions/` (the public-domain package plus four pack files).
- Built frontend: 26 files copied into `dist/`, exactly as built on the desktop side, with one scrub described below.
- Sibling total after the new server files: 67 Rust source files under `src-tauri/src`.

The crate was renamed for the sibling product: package `marquee-self-hosted` version `0.1.0`, library `marquee_self_hosted_lib`, server binary `marquee-self-hosted-server` (see `src-tauri/Cargo.toml`). Desktop-only dependencies (the Tauri crates and plugins, its build script, the operating system keyring crate, the Windows crate, and the updater-only HTTP alias crates) were removed. A test-only tower dependency was added for router tests.

Two scrubs were applied to example addresses in copied test data and in the built frontend placeholder, so a personal example server address from desktop test data does not live in this repository. In Rust tests, example LAN addresses were renumbered inside the same private ranges (72 replacements), preserving what each test checks. In the built frontend bundle, a placeholder server address was changed to a loopback placeholder (7 replacements). Test logic is unchanged.

## What was swapped

### Server entry point

- `src-tauri/src/lib.rs` (new) declares the copied core modules plus the new `server` module. There is no Tauri builder and no plugin registration.
- `src-tauri/src/main.rs` (new) builds the same application state the desktop builds (database, image cache, services), then serves HTTP with axum. Startup fails with a plain message and a non-zero exit if configuration, the data folder, the database or the image cache cannot be opened. Secret values are never printed.

### HTTP routes (`src-tauri/src/server/mod.rs`)

- `POST /api/invoke` takes `{ command, args }` and returns the command result as JSON, or the shared `AppError` envelope (`code`, `message`, `diagnosticsId`, optional `retryAfterSec` and `externalUrl`) with a matching HTTP status: validation 400, unauthorized 401, not found 404, not implemented 501, database busy 503, other errors 500.
- `GET /healthz` returns a small status object. It sits behind the same front proxy middleware as everything else.
- All other GET and HEAD requests serve files from the copied `dist` folder. A missing path with a file extension returns 404. A missing path without an extension returns `index.html` (single page app fallback). Parent directory segments, backslashes and embedded null bytes in the path are rejected, and the file is resolved segment by segment under the dist folder.

### Command dispatch (`src-tauri/src/server/dispatch.rs`)

Implemented against the copied core:

- `app_info`
- `bootstrap`
- `settings_get`
- `settings_update`
- `library_list`
- `continue_list`
- `history_list`

Every other command name, including desktop commands that exist but are not wired yet, returns the structured `NOT_IMPLEMENTED` error with HTTP 501. That is the honest answer for a new server: the name is recognised as not implemented, not silently ignored and not reported as success.

### Front proxy trust (`src-tauri/src/server/front_proxy.rs`)

- One front proxy does sign in. This server trusts the `Remote-User` header only with proof from that proxy: the `x-marquee-proxy-proof` header must match `FRONT_PROXY_SHARED_SECRET` from deployment configuration. The comparison hashes both values and compares the digests without data-dependent early exit.
- The subject is read from `Remote-User`, trimmed, and must be non-empty, at most 256 characters and free of control characters. On success it is carried to handlers as a `RemoteUser` request extension.
- Any request missing proof, with a wrong proof, missing the subject, or arriving while no proof secret is configured is rejected with HTTP 401 and the `UNAUTHORIZED` error envelope. The middleware covers the invoke endpoint, the health endpoint and static files alike. There is no exemption path.
- Binding defaults to loopback: `MARQUEE_BIND_ADDR` defaults to `127.0.0.1:8787`. The app port must not be published directly; reach the server only through the front proxy.

### Secret storage

- `src-tauri/src/storage_crypto.rs` (rewritten, same `encrypt`, `decrypt`, `is_encrypted` and `PREFIX` signatures): values are protected with an authenticated cipher keyed by `APP_SECRET_KEY` from deployment configuration. Each value gets a fresh 16 byte random nonce. The stored form is `appsec:v1:` plus base64 of nonce, ciphertext and a 32 byte authentication tag, built from HMAC-SHA256 domain separated constructions. A tampered nonce, ciphertext or tag fails closed. Desktop values protected by the old operating system mechanism are rejected as an unsupported version, never returned as plaintext. In non-test builds a missing or empty `APP_SECRET_KEY` fails closed. Test builds fall back to a fixed throwaway test key so the copied core tests run without deployment configuration; that fallback is compiled only under `cfg(test)` and is not in the server binary.
- `src-tauri/src/security/keyring.rs` (rewritten backend, same signatures and credential types): the operating system credential manager is replaced by a small encrypted JSON store file in the deployment data directory (`marquee-secret-store.json`, or `MARQUEE_SECRET_STORE_PATH`). Every value in it is encrypted through `storage_crypto`. TMDB key and media server token read, write and delete functions keep their existing signatures, so core call sites did not change. If the deployment key is missing, reads and writes report the secret store as unavailable instead of storing plaintext.
- `src-tauri/src/error.rs` (small edits only): the Tauri and keyring error conversions were removed with their crates. The secret store unavailable message now names the secret store generically. Two codes were appended at the end of the enum (`NOT_IMPLEMENTED`, `UNAUTHORIZED`) with constructors; all existing codes and the envelope shape are unchanged.
- `src-tauri/src/state.rs` (one wording change): a startup warning now says the secret store is unavailable instead of naming a desktop credential manager.

### Server configuration (`src-tauri/src/server/config.rs`)

Environment variables only, resolved once at startup. Names only, never values:

- `MARQUEE_BIND_ADDR`: listen address, default `127.0.0.1:8787`.
- `MARQUEE_DATA_DIR`: data folder, default `data` (database, image cache and secret store live here).
- `MARQUEE_DIST_DIR`: folder holding the built frontend with `index.html`; without it, nearby `dist` folders are tried.
- `FRONT_PROXY_SHARED_SECRET`: shared proof secret exchanged with the front proxy.
- `APP_SECRET_KEY`: deployment key for encrypted secret storage in this crate.
- `MARQUEE_SECRET_STORE_PATH`: optional secret store file override.

## What remains

- Frontend transport: the copied `dist` bundle still calls the desktop Tauri invoke bridge, because the frontend source was not copied or changed in this slice. The served shell loads, but its calls do not reach `/api/invoke` yet. Swapping the frontend call path to this HTTP endpoint is later work. The endpoint itself was verified directly over HTTP (see below), not through the browser UI.
- Most desktop commands are not implemented on the server yet and return `NOT_IMPLEMENTED` (501). That includes catalog, playback, media server management, extensions, TMDB key management commands, opener flows and the native player.
- User isolation: `Remote-User` is authenticated and propagated, but stored data is still the single local profile from the copied schema. There is no users table and no per-user scoping yet, and no new migration was added. The subject is the stable key a later slice scopes by.
- Proof is a shared secret header only. mTLS as an alternative proof was not implemented in this slice.
- No Dockerfile, no TLS termination and no OIDC exist yet. OIDC stays deferred, as decided.
- Desktop stored secrets are not migrated. Values protected by the old desktop mechanisms must be re-entered through later commands once they are implemented, or migrated by a dedicated slice.
- `pnpm check` and `pnpm build` were not run in this folder, because the frontend source is not part of this slice; `dist` is the copied desktop build artifact.

## Verification actually run

Run from the sibling repository root in this session, after the last code change:

- `cargo fmt --manifest-path src-tauri/Cargo.toml --check` : exit 0.
- `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` : exit 0.
- `cargo test --manifest-path src-tauri/Cargo.toml` : exit 0. Library tests: 492 passed, 0 failed, 2 ignored (the ignored tests are the pre-existing live-service smoke tests that require environment credentials). Binary tests: 0 run. Doc tests: 0 run.
- `cargo build --manifest-path src-tauri/Cargo.toml` : exit 0.
- Live smoke run of the built server binary on a loopback port with a temporary data folder and ephemeral process-only secrets: a bootstrap invoke without proof returned 401; with proof and a `Remote-User` subject, `bootstrap` returned HTTP 200 with `schemaVersion` and `settings` in the payload; `library_list` returned HTTP 200 with an empty list; an unimplemented command returned HTTP 501 with `NOT_IMPLEMENTED`; a client route returned the served `index.html`. The smoke data folder and process secrets were removed afterwards and are not recorded anywhere.

New unit tests in this slice cover the front proxy proof middleware (valid proof and subject, missing proof, wrong proof, missing subject, blank subject, unconfigured proxy failing closed, and the subject reaching a handler) and the crypto round trip (plaintext and unicode round trip, empty value, malformed ciphertext, fresh nonce per value, tampered ciphertext rejected, wrong key rejected, and the derived environment key round trip). Router tests also cover invoke rejection without proof, the bootstrap, settings and library dispatches, the not implemented response, the single page fallback, a missing asset 404 and static files requiring proof.

## Boundaries kept

- No file in the desktop repository was changed.
- No push, tag, release or `marquee-releases` change was made.
- No em dash characters and no emoji were added to code, docs or comments in this slice.
- No secret value, credential or personal server address was written into any file, log, note or message by this slice.
