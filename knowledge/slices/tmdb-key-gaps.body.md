Four TMDB key gaps were fixed on branch fix/tmdb-key-gaps from origin/main, with the full gate contract recorded in docs/TMDB-KEY-GAP-FIXES.md.

- Background season cache: the verified subject is threaded from the web dispatch into the extension service, so the cache uses the caller's own stored key first and the deployment default only as fallback, the same rule as AppState::tmdb_for.
- Save key: tmdb_set_key now runs the same live TMDB check as Test before writing, so a rejected key is never stored, and no response carries key material.
- Clear copy: Settings and the app announcement read the returned demoMode and keyPresent instead of always claiming the demo catalogue.
- Secret store: on Unix the staging file is created and enforced at 0o600 before the atomic rename. Windows keeps the inherited user-profile ACL, which is documented as a partial limit.

Gates on Windows: cargo fmt check exit 0, cargo clippy with warnings as errors exit 0, cargo test 690 passed with 3 ignored and 0 failed, pnpm check exit 0, pnpm test 9 passed and 0 failed, pnpm build exit 0.

Limits: the Unix permission test runs only on Unix, and the Windows ACL restriction stays inherited. No real TMDB request was made by the tests.

Related canon notes: [[Marquee Self-Hosted extension gaps closed]] records the extension web API and TMDB key residuals this slice closes, and [[Marquee Self-Hosted knowledge layer]] records the claim gate used for this writeback.
