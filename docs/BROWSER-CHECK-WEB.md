# Browser check web slice: user-assisted scoped cookie handoff for same-origin proxied web rows

Marquee Self-Hosted is a separate self-hosted multi-user product for a homelab. It is not a refactor of the Marquee desktop app. This document records the accepted browser-check web prototype: a user-assisted, scoped cookie handoff for authenticated same-origin proxied web rows only. The server adds no server-side browser and no automated solving. The person solves the real challenge, and Marquee never clicks, solves or fabricates a clearance cookie.

Code folder: `REPO_PLACEHOLDER`

## Owner decision

Owner decision on 2026-12-11: viewers and the server share the same network and public egress. On that basis the owner authorized a prototype of a user-assisted scoped cookie handoff, reusing the challenge-store approach already ported, for same-origin proxied web rows only.

- Scope is authenticated same-origin proxied web rows only. Native rows and direct headerless rows are honestly excluded.
- There is no server-side browser and no automated solving.
- The person solves the real challenge in their own browser. Marquee never clicks, solves or fabricates a clearance cookie.

The matching sibling vault decision note was recorded before any code for this prototype.

## The four commands

Four commands are now web dispatch arms:

| Command | Purpose |
| --- | --- |
| `browser_check_probe` | Probe whether a same-origin proxied web row is challenged |
| `browser_check_open` | Return the server-computed page URL for the person to open |
| `browser_check_poll` | Poll the check state, and submit a clearance cookie when one is pasted |
| `browser_check_cancel` | Cancel the check and clear only the owning tenant's stored cookie |

Subject and tenant come from the verified proxy identity, resolved before handler logic runs. Handlers use strict input shapes and do not read a tenant, user or subject from the request body. Handles are tenant-bound: an unknown handle and a cross-tenant handle answer identically, so one tenant cannot learn whether another tenant's handle exists.

## Tenant-bound flow

1. Probe asks the upstream through the same-origin proxied entry and reports whether the reply looks challenged.
2. Open returns a server-computed page URL with no query, fragment or credentials. The browser opens that page externally, and the person solves the real challenge there.
3. Poll without a cookie reports the current waiting state for the owning tenant's handle.
4. Poll with a cookie is the deliberate submit path described below. The host and the same-origin entry come from the stored handle, never from a submitted host value.
5. Solved is reported only after verification, described below. Failure clears the cookie and stays waiting, with honest retry copy.
6. Cancel clears only the owning tenant's cookie for that handle. Timeout likewise clears only the owning tenant's cookie.

No loopback listener was added for this slice, and `PstreamProxy::without_loopback_listener` is unchanged.

## Cookie store and submit rules

The cookie store is keyed by `(tenant, host)`:

- A per-tenant bound of eight hosts applies. One tenant cannot read or evict another tenant's entries.
- Entries carry a 15-minute TTL.
- Stored cookies attach only to https requests.
- There is no cross-tenant read or eviction.

Poll with a cookie is the deliberate submit path:

- The host and entry come from the stored handle.
- Only `cf_clearance` is accepted, either as a bare value or as one named pair.
- Bounds are 4096 bytes for the header and 2048 bytes for the value, with no control bytes and no whitespace inside the value.
- Duplicates and other cookie names are refused.
- Submissions are rate limited to five per check and ten per tenant per 60 seconds.
- The cookie value is never echoed in responses or errors, and no logging was added for it.

## Verify before solved

Solved is reported only after `verify_same_origin_not_challenged` re-asks the upstream through the same-origin entry with the submitted cookie and finds the page no longer challenged. A failed verification clears the cookie and stays waiting. A pasted cookie alone never reports solved.

On a verified solve the cookie is retained for playback up to the 15-minute TTL, still scoped to its tenant and host and still https-only on attach.

## Frontend panel

The web player panel for this flow has:

- An external link to the server-computed page URL returned by open.
- A scoped password field for pasting the clearance cookie value, so the value is masked in the panel.
- Honest waiting, failed, cancelled and timed-out states.

The desktop Tauri branch is unchanged. This slice changes only the web panel path.

## Still returning 501

The 501 test was updated only for the four browser-check commands. These commands remain 501 on the web surface in this slice:

- `extension_open`
- `fork_registry_preview`
- `fork_registry_import`
- `cloudstream_preview`
- `cloudstream_import`
- `player_native_open`
- `player_native_command`
- `player_source_open`
- `update_feed_probe`

## Code files in this slice

- Modified: `src-tauri/src/ext/pstream_proxy.rs`
- Modified: `src-tauri/src/server/dispatch.rs`
- Modified: `src-tauri/src/server/mod.rs`
- Modified: `src-tauri/src/state.rs`
- Modified: `src/lib/api.ts`
- Modified: `src/lib/components/Player.svelte`
- New: `src-tauri/src/server/browser_check.rs`

## Gates and verdict

Muse Ember reviewed this slice and accepted it for writeback and local commit with no blocker. The reviewer re-ran the gates:

- `cargo fmt --all -- --check` exited 0.
- `cargo clippy --all-targets -- -D warnings` exited 0.
- `cargo test` reported 677 passed, 0 failed and 3 ignored.
- `pnpm check` reported 0 errors and 0 warnings.
- `pnpm build` succeeded, with only the pre-existing chunk warning.

Build output was restored after the review build and the newly hashed assets from that build were deleted. The reviewer used `CARGO_BUILD_JOBS=2` after a heavy-helper wait queued behind another job.

Verdict: accept for writeback and local commit.

## Residuals and limits

These limits are recorded honestly and remain open:

- No real challenge was solved, no browser click-through was run, and no live server smoke was run. All evidence is mock upstreams and in-process router tests.
- Shared egress covers the IP leg only. The server fetch user agent differs from the person's browser user agent, so a real `cf_clearance` may still fail verification. The failure mode is honest: the check stays waiting with retry copy and never falsely reports solved.
- `validate_page_url` does not recheck `public_https_url` as desktop open does. This is a defence-in-depth gap that is unreachable in the production paths used today.
- A single pasted pair with a non-`cf_clearance` name is treated as a bare value and then fails verification harmlessly.
- Cancel after solved does not clear the retained cookie. Never-opened handles expire only on the next registration sweep. Both behaviours match the desktop semantics, and the solved cookie is retained up to the 15-minute TTL for playback.
- Format-invalid submissions are refused before rate-limit counting. Valid-format wrong cookies do count toward the rate limits.
- Web panel copy says the cookie is kept while the check is open. After a solve, the cookie is retained up to the TTL for playback.
- The web deadline is enforced on open and submit rather than by a background timer. There is no popup to close and no cookie before a submission.
- Probe confirmation uses one in-memory same-origin ask with the same body markers, rather than the desktop path's two loopback reads.
- This document does not claim that a real challenge was solved.
