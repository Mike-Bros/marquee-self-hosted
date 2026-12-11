# Extension packs

Status as of 2026-12-10. This document records which extension files ship with Marquee Self-Hosted and which are only local testing material. The owner corrected an earlier assumption on 2026-12-10: the manually copied packs are for testing all features and are not shipped.

## Shipped files

These are the core embedded extension files copied in slice 7. They are tracked in git and are part of the product:

- `extensions/public-domain/manifest.json`
- `extensions/public-domain/index.js`
- `extensions/public-domain/icon.svg`
- `extensions/public-domain/README.md`
- `extensions/legal-aether-pack.json`
- `extensions/embed-aether-pack.json`
- `extensions/template-source-pack.json`
- `extensions/community-sample.mqx`

The Rust core embeds them at compile time: `src-tauri/src/ext/builtin.rs` embeds the public-domain package, `src-tauri/src/ext/aether.rs` embeds the three pack files, and the community sample test in `src-tauri/src/ext/service.rs` embeds the mqx archive. No product code changed in this slice.

## Local testing-only packs

The following files are present in the sibling `extensions/` folder for local feature testing only. They are not shipped, not staged and not committed, and they stay untracked:

- `aether-source-pack.json`
- `aniflow-pack.json`
- `anikoto-pack.json`
- `build-youplex-pack.ps1`
- `cno-pack.json`
- `hianime-pack.json`
- `vidcore-pack.json`
- `vixsrc-pack.json`
- `youplex-pack.json`
- `youplex-source.js`

The owner copied these into the sibling folder manually. This session copied none of them: all ten were already present when it started, and each one is byte identical to the desktop file of the same name (SHA-256 compared file by file).

## Inventory notes

- Sibling `extensions/` folder: 14 top-level files plus the `public-domain` folder (4 files).
- Desktop `extensions/` folder: the same 14 top-level files plus the `public-domain` folder and an unpacked `community-sample` folder (4 files).
- Every top-level file in the sibling folder is byte identical to the desktop file of the same name.
- The public-domain files are byte identical in both repositories.
- The desktop has an unpacked `community-sample` folder while the sibling has the packaged `community-sample.mqx`. The mqx archive is the shipped tracked form and is byte identical in both repositories, so the unpacked folder was not copied; copying it would duplicate the same extension.

## Validation checks run

All checks were run in this session on 2026-12-10 against the sibling files:

- JSON parse: PowerShell `ConvertFrom-Json` on every `.json` file in `extensions/`. 11 files parsed, 0 failures.
- JavaScript syntax: `node --check extensions/youplex-source.js`. Passed.
- PowerShell syntax: `[System.Management.Automation.Language.Parser]::ParseFile` on `extensions/build-youplex-pack.ps1`. No errors.
- Secret scan of the ten testing-only files: regular expression scan for email addresses, localhost or private network URLs, credential words (api key, secret, password, bearer, authorization, cookie, token, session id, private key) and 40 or more character token-like strings. No hits. A URL host inventory was also reviewed, and all hosts are public service hostnames.
- No live service test was run and no credential was added.

## Deliberately excluded

- The ten testing-only packs are excluded from git, from the shipped set and from any release.
- No file was excluded for a secret concern, because the scan found no secret value, credential, cookie, personal server URL or email address.
- The unpacked `community-sample` folder from the desktop was not copied, as explained in the inventory notes.
- Nothing was removed from the core shipped set.

## Not verified

- The testing-only packs were not run against live services, so their working state is the owner's report, not something this session verified.
- The extension host behavior with the testing-only packs loaded from disk was not exercised in this session.
- No compile or test run was needed or done in this slice, because no Rust, frontend or product code changed.

## Phase 1a: extension_list web API

Status as of 2026-12-10. The owner accepted all five decisions of the extension web API plan (plan `654d0ea3-8593-49f8-bda3-4a3f4abaf8aa`) on 2026-12-10, recorded in project knowledge note `6bd7bd29-3085-4655-a7bb-9b4f23129e3e`. Phase 1a is scoped to `extension_list` only: no built-in seeding, no migration, no extension stream route and no new loopback listener. The other four decisions remain planned, not done.

What changed:

- `extension_list` is the only new dispatch arm in `src-tauri/src/server/dispatch.rs`. Every other extension, fork and CloudStream command still answers the structured `NOT_IMPLEMENTED` error with HTTP 501.
- `db::scoped::extensions_list` and `db::scoped::extension_get` bind only the verified tenant scope. A tenant id or user id in the request body is never read.
- `ext::service::list_scoped` maps rows through `info_from_row` to the safe `ExtensionInfo` DTO, in the same source order the desktop list uses.
- `map_row` and `info_from_row` were widened to `pub(crate)` with unchanged bodies.
- The server-side SELECT reads the real `manifest_json` and `code` only to derive DTO fields such as capabilities, legal kind, description and embed resolver. `ExtensionInfo` has no field for either, and storage values are never selected, so no raw code, raw manifest or storage value reaches the browser.

Seven new tests: four in `src-tauri/src/server/mod.rs` and three in `src-tauri/src/db/scoped.rs`. They prove cross-tenant invisibility, that a body `tenantId` or `userId` is ignored, that a missing or reserved (`maintenance:local`) subject answers 401, that derived fields are present, and that the wire JSON carries no raw code, raw manifest, storage value, token pattern, or `code` or `manifestJson` key.

Verification and limits:

- Reviewer gate on the final diff: `cargo fmt --check` clean, `cargo clippy --all-targets -- -D warnings` clean, `cargo test` 585 passed, 0 failed, 3 ignored, `git diff --check` clean.
- Not verified: no live browser run in this slice, and no per-command live probe of the 501 names beyond the dispatch fallthrough. No real movie was played through an extension in this slice.
- Nothing needs to change on the desktop end.
