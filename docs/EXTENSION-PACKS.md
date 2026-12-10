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
