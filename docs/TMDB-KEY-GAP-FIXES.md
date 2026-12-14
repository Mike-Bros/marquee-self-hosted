# TMDB key gap fixes

Status: implemented on branch `fix/tmdb-key-gaps`, created from `origin/main`, on 2026-12-13. The owner approved "fix functional gaps" on 2026-12-13. These four gaps are the whole scope, and no other feature work is included.

## Fix 1: the background season cache uses the caller's key

Before: `ExtensionService::ensure_season_episodes` in `src-tauri/src/ext/service.rs` passed only `self.tmdb_credential` to the background `refresh_season_episodes`. In production that field is none, so the refresh fell back to `read_tmdb_key`, the deployment default. A subject with only their own stored key and no deployment default therefore missed the background episode cache.

After: the verified subject is threaded from the web dispatch (`extension_plan`, `extension_progress` and `browser_check_probe`) through `plan_scoped` and `progress_scoped` into `ensure_season_episodes`. The credential rule matches `AppState::tmdb_for`: the subject's own stored key first, the deployment default only when the subject has no own entry, and an unusable stored key yields no credential instead of borrowing the default. Maintenance paths without a subject keep the deployment default. No key value is logged.

Tests: `season_credential_follows_the_subject_first_rule` proves the precedence rule, and `season_cache_uses_the_subject_key_without_a_deployment_default` writes a subject key, asserts that no deployment default exists, runs the background cache and observes two inserted episodes.

## Fix 2: Save validates against TMDB before storing

Before: `tmdb_set_key` in `src-tauri/src/server/dispatch.rs` stored any shape-valid key and answered `keyPresent: true`, `keyKind` from the shape and `demoMode: false`, even when TMDB rejected the key.

After: Save runs the same live TMDB check as Test (`TmdbService::test_key`) on the typed key before writing. A rejected key is not stored, and the error carries only the code and message, never key material. The response shape stays `keyPresent`, `keyKind` and `demoMode`, now measured from the caller's TMDB view after the write. Test and Save share one check helper.

Tests: `tmdb_set_key_refuses_a_key_tmdb_rejects_and_stores_nothing` runs the dispatch against a local stand-in TMDB that answers 401, asserts `TMDB_401`, asserts that the key is absent from the response and asserts that the secret store has no entry for the subject. The existing set, isolation and clear tests now run against a stand-in that answers 200.

## Fix 3: clear-key copy is honest

Before: `SettingsPage.svelte` always said "Key cleared. Using the demo catalogue." after Clear, and `app.svelte.ts` announced the same, even when a deployment default still served live data.

After: both read the returned `demoMode`, `keyPresent` and `keyKind`. When a key remains, the page says "Key cleared. Live TMDB data stays available from the deployment key." and the announcement says "Live TMDB data is available." When none remains, both say the demo catalogue is in use. No server field was added, because the existing result already answers this.

Tests: `tests/tmdb-key-copy.test.ts` covers the cleared-with-deployment-key case, the demo case and the announcement.

## Fix 4: restrictive permissions on the secret store

Before: `write_map_unlocked` in `src-tauri/src/security/keyring.rs` wrote the encrypted JSON to a temp file with default permissions and renamed it over the store.

After: on Unix the temp file is created with `0o600` through `OpenOptionsExt::mode`, and an existing staging file is narrowed to `0o600` before the new bytes are written. The atomic rename and the encryption are unchanged.

Windows: the standard library has no ACL API, so the encrypted file keeps the ACL it inherits from the deployment data directory under the user profile, which is normally restricted to the signed-in user. No dependency and no unsafe code were added. This part is honest but partial on Windows.

Tests: `secret_store_file_is_owner_only_on_unix` asserts that the store file mode is `0o600`. It is compiled only on Unix, so the Windows gate run does not execute it; the Linux CI job does.

## Gates

All commands were run on Windows on 2026-12-13, from the repository root.

| Command | Exit | Result |
|---|---|---|
| `cargo fmt --manifest-path src-tauri/Cargo.toml --check` | 0 | no diff |
| `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` | 0 | no warnings |
| `cargo test --manifest-path src-tauri/Cargo.toml` | 0 | 690 passed, 3 ignored, 0 failed |
| `pnpm check` | 0 | 0 errors, 0 warnings |
| `pnpm test` | 0 | 9 passed, 0 failed |
| `pnpm build` | 0 | built, with the existing chunk size warning |

## Limits

- Windows has no standard-library ACL control, so the Windows secret store relies on the inherited user-profile ACL. Only the Unix path sets an explicit mode.
- The Unix permission test does not run in the Windows gate run. It is part of the Linux CI job.
- The TMDB validation tests use a local stand-in server. No real TMDB request was made by the tests.
