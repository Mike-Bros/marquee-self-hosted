# Clippy 1.100 fix

Accepted 2026-12-12. This note records the Clippy 1.100.0 cleanup accepted in two Rust files and the evidence behind the verdict.

## Defect

Clippy 1.100.0 with `-D warnings` rejected two shapes:

- `src-tauri/src/ext/pstream_proxy.rs`, function `cookie_scheme_allowed`: the early `https` return sat before the test-only loopback branch, and the function ended with a trailing `false`.
- `src-tauri/src/stremio/service.rs`, the resume position filters in `StremioService::plan` and `StremioService::plan_scoped`: each filter closure expanded a zero check into an `if` with an explicit `return false` and a final `true`.

## Fix

- `cookie_scheme_allowed` keeps the test-only loopback branch first and ends with `url.scheme() == "https"`. The truth table is identical: https is allowed, loopback http is allowed in test builds only, and every other URL is refused.
- Both resume filters became `.filter(|value| *value != 0)` after the existing non-negative filter.

The fix adds no allow attribute and changes no lint configuration, toolchain pin, CI workflow or test. The test suite is unchanged.

## Reviewer verdict

Muse Ember accepted the uncommitted two-file diff as is on 2026-12-12 after rerunning formatting, Clippy 1.100.0 and the test suite.

## Gates under Rust 1.100.0

- Formatting check: clean.
- Clippy with `-D warnings`: clean.
- `cargo test`: 687 passed, 0 failed, 3 ignored.

## Non-blockers

- The Clippy stage ran incrementally rather than from a clean target directory.
- No separate release build was run.

## Boundaries

This fix creates no tag and no release. It only removes Clippy findings, and runtime behavior is unchanged.
