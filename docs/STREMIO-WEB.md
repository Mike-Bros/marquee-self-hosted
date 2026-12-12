# Stremio web slice: Stremio addon commands on the web surface

Marquee Self-Hosted is a separate self-hosted multi-user product for a homelab. It is not a refactor of the Marquee desktop app. This document records the accepted Stremio web slice: all nine desktop Stremio addon commands at `marquee/src-tauri/src/lib.rs` lines 136 to 144 are now on the sibling web surface with the exact same names. Handlers live in the new `src-tauri/src/server/stremio.rs`, dispatch arms live in `src-tauri/src/server/dispatch.rs`, and the scoped service methods live in `src-tauri/src/stremio/service.rs`. The mock upstream used by the web tests lives in `src-tauri/src/stremio/mock.rs`.

Code folder: `REPO_PLACEHOLDER`

## The nine commands

| Command | Web handler purpose |
| --- | --- |
| `stremio_addon_add` | Add a Stremio addon for the caller tenant from a manifest URL |
| `stremio_addon_list` | List Stremio addons owned by the caller tenant |
| `stremio_addon_remove` | Remove a Stremio addon owned by the caller tenant |
| `stremio_addon_toggle` | Enable or disable a Stremio addon owned by the caller tenant |
| `stremio_addon_streams` | Return streams whose URLs are authenticated same-origin proxy paths |
| `stremio_addon_health` | Report health for a Stremio addon owned by the caller tenant |
| `stremio_addon_open` | Return a validated token-free URL for the browser to open |
| `stremio_addon_plan` | Build a playback plan whose URLs are authenticated same-origin proxy paths |
| `stremio_addon_progress_set` | Save scoped playback progress for a Stremio addon title |

## Adaptation map

Differences are the web edges only. The copied Stremio service core is reused, and the desktop Tauri path is unchanged.

- Identity first: subject and tenant come from the verified proxy identity, resolved before any handler runs. No handler reads a tenant, user or subject from the request body.
- Strict input shapes: every handler refuses unknown fields at the top level and inside nested inputs. Nested inputs carry `deny_unknown_fields`, and `stremio_addon_list` takes an `EmptyArgs` shape, so a smuggled tenant field beside the documented arguments answers `VALIDATION` before handler logic runs.
- Tenant scoped rows: addon rows are read and written through the scoped database layer with the caller tenant bound in the same statement. A cross-tenant addon id answers like an unknown one.
- Secret storage: the manifest URL and the manifest document are stored only in encrypted tenant-namespaced secret entries under `APP_SECRET_KEY`, keyed `stremio:{tenant}:manifest-url:{addon_id}` and `stremio:{tenant}:manifest-json:{addon_id}`. The SQLite row keeps a `manifest-sha256` placeholder, and `manifest_url` is empty in browser info, so no manifest address reaches the browser.
- Same-origin streams: stream, subtitle and plan URLs returned to the browser are authenticated same-origin `/extension-stream/{id}` paths scoped to the tenant. The upstream address and any signed query stay in the server-side proxy entry. Token-bearing handoff items are dropped, and a plan source page is cleared for the same reason.
- No global offer rows: web streams and list write no global offer rows, because offers have no tenant column.
- External open: `stremio_addon_open` returns a validated token-free URL, and the frontend opens it only in web mode. The server opens nothing itself, and the desktop Tauri opener path is unchanged.
- Error scrubbing: stream and plan handler errors have any external URL scrubbed before they ride the envelope, so no upstream address leaks in an error.

## Migration 0011

`src-tauri/migrations/0011_stremio_tenancy.sql` makes Stremio addons tenant-owned by addon id:

- It drops the global `UNIQUE(id)` on `stremio_addons`.
- It keeps the composite primary key `(tenant_id, id)` and `UNIQUE(tenant_id, manifest_url)`.
- It rebuilds `stremio_addon_logs` with a composite `(tenant_id, addon_id)` foreign key to the addon row, the same shape migration 0010 gave extension logs. Log rows are backed up and rebuilt against the owning addon row, because SQLite cannot alter a foreign key in place.

Two tenants can now own the same addon id, with logs bound to the owning tenant row.

## Security design

- Subject and tenant come from the verified proxy identity, never the body. A tenant, user or subject field in a request body is never read and never selects the target.
- Manifest material stays server side: the manifest URL and document live only in encrypted tenant-namespaced secret entries under `APP_SECRET_KEY`. The database row keeps a digest placeholder, and browser info carries an empty `manifest_url`.
- Streams, subtitles and plans carry only authenticated same-origin `/extension-stream/{id}` paths. The proxy entry is owned by the caller tenant, and a cross-tenant entry id does not resolve.
- Handoff URLs returned for opening are validated before they reach the browser, and token-bearing parameters refuse the open. The desktop public https policy plus a token-free query and fragment is the web handoff rule.
- Web streams and list write no global offer rows, so one tenant's addon answers cannot create shared offer state for another tenant.

## Reviewer fix applied

Muse Ember reviewed the slice, required one narrow fix, rechecked it, and accepted for writeback and local commit with no blocker. The fix is in `url_has_token_param` in `src-tauri/src/stremio/service.rs`:

- The function now iterates `(name, value)` pairs from the parsed query or fragment, reconstructs the percent-decoded `"{name}={value}"` pair, and needle-scans that reconstructed pair against the token-name list.
- The original name check and the raw-segment scan are kept unchanged beside the new reconstructed-pair scan.
- This closes a bypass where a token name followed by a percent-encoded equals sign parsed as one pair with no literal separator, so the name check missed it and the token-bearing URL could have reached the browser in a handoff.
- An `open_scoped` test asserts that a watch URL whose query hides the token name behind a percent-encoded equals sign answers `ExtensionDenied`, and that the error message contains no secret value.

Migration 0011 was unchanged by the fix. `proxy.rs` and `pstream_proxy.rs` are unchanged, and no check was weakened, no feature was disabled, and no 501 command was enabled by the fix.

## Still 501

The 501 test was updated only for `stremio_addon_list` and `stremio_addon_plan`, which are now implemented. Still `NOT_IMPLEMENTED` (HTTP 501): `extension_open`, the browser check commands (`browser_check_probe`, `browser_check_open`, `browser_check_poll`, `browser_check_cancel`), the fork commands (`fork_registry_preview`, `fork_registry_import`) and the CloudStream commands (`cloudstream_preview`, `cloudstream_import`), `player_native_open`, `player_native_command`, `player_source_open` and `update_feed_probe`.

## Gates and verdict

Gates were re-run by Muse Ember after the fix. They were not re-run by the writeback worker in its own session, and this document does not claim otherwise.

After the fix:

- `cargo fmt --all -- --check`: exit 0.
- `cargo clippy --all-targets -- -D warnings`: exit 0, no warnings.
- `cargo test`: 659 passed, 0 failed, 3 ignored.

Before the fix, the reviewer also re-ran:

- `pnpm check`: 0 errors and 0 warnings.
- `pnpm build`: OK, with only the pre-existing chunk-size warning.

Dist was restored after that build and the new hashed assets were deleted. Verdict: accepted for writeback and local commit, with no blocker.

## Residuals, recorded honestly

- No real Stremio addon, manifest fetch, stream or CDN playback was run, and no browser click-through was run. All evidence is mock-upstream tests plus type and build checks. A live smoke is recommended before any release. No real addon playback happened in this slice evidence.
- Real-cardinality cases are untested: live HLS playlist rewriting, cross-host redirects, and subtitle conversion on real addon subtitles.
- Proxy registration allows redirects only to the stream host itself, so a real CDN that redirects cross-host may answer 502.
- Migration 0011 was proved safe on a seeded pre-0011 database externally, but it has no in-repo upgrade-with-data regression test.
- Theoretical legacy plaintext manifest rows from before this slice are skipped generically and have no secret-store entry.
- The install-global IMDb cache can be written by one tenant's addon and affects catalogue titles for others. This is a pre-existing desktop pattern.
- Token scanning is name-based only, so path-embedded tokens and non-token-named signed parameters such as `sig`, `key` or `auth` are not scanned. This matches desktop parity.
- `register_stream_url` does not itself revalidate scheme or host, because its call sites are guarded.
- A re-add failure at the database step can delete the secrets of an existing same-id addon.
- Unscoped desktop-copy methods remain in the service with no production callers.
- The manifest JSON secret is written but never read back.
- The frontend opens handoff URLs after an await, so some browsers may block the popup.
- Hostname-string private-host checks are not rechecked against DNS at fetch time. This matches desktop behaviour.

## Boundaries kept

- No file in the desktop repository or the desktop vault was changed by this writeback.
- No push, tag, publish or release was made.
- No secret value, credential, personal server URL or email address is in this document.
- No em dash and no emoji were added.
