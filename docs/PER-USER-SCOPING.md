# Per-user scoping and the tenant base

Marquee Self-Hosted is a separate self-hosted multi-user product for a homelab. It is not a refactor of the Marquee desktop app. This document records slice 8: the tenant base, the first claim, the one scoped data access module and the local console role path.

Code folder: `REPO_PLACEHOLDER`

## The schema change

One new migration, `src-tauri/migrations/0009_tenants.sql`, registered in `src-tauri/src/db/migrations.rs` as version 9. Migrations 0001 to 0008 were not edited.

Three identity tables are created:

- `users`: `id`, a stable `subject` key, a `role` of `owner` or `member`, and timestamps. A unique index on `subject` is the global unique constraint. A partial unique index allows at most one row with the owner role, so a second owner cannot exist.
- `tenants`: `id`, a display `name`, and timestamps.
- `tenant_members`: `(tenant_id, user_id)` pairs with a tenant-first primary key and a `user_id` index. It is many to many on purpose. One tenant per user is the landing shape, not a schema rule, so a household tenant can hold several users later without another migration.

Every user-owned table now carries a scope column:

| Table | Scope column | Primary key after 0009 |
| --- | --- | --- |
| `settings` | `user_id` | `(user_id, key)` |
| `library` | `tenant_id` | `(tenant_id, title_id)` |
| `playback_state` | `tenant_id` | `(tenant_id, title_id, episode_id)` |
| `history` | `tenant_id` | `id` (rowid alias), tenant-first indexes |
| `media_servers` | `tenant_id` | `(tenant_id, id)` plus `UNIQUE (id)` |
| `media_playback` | `tenant_id` | `(tenant_id, server_id, item_id)` |
| `extensions` | `tenant_id` | `(tenant_id, id)`; 0010 dropped the global `UNIQUE (id)` |
| `extension_storage` | `tenant_id` | `(tenant_id, extension_id, key)` |
| `stremio_addons` | `tenant_id` | `(tenant_id, id)` plus `UNIQUE (id)` and `UNIQUE (tenant_id, manifest_url)` |

Composite indexes were rebuilt to start with the scope key, for example `library(tenant_id, updated_at DESC)` and `history(tenant_id, watched_at DESC)`.

Two details are deliberate:

- `history` keeps its integer row id because it is the rowid alias inserts rely on. Every lookup index is tenant-first instead.
- `media_servers` and `stremio_addons` keep a globally unique TEXT id next to a tenant-first primary key, and the secret store is still keyed by the media server id. `extensions` kept one in 0009 as well, but 0010 removed the global unique so the same package id can belong to several tenants, and its child tables use composite tenant foreign keys instead.

The migration preserves existing rows. Rows written before any identity existed are assigned to a reserved maintenance scope: user 1 and tenant 1. That user has no tenant membership, so no request subject can resolve to it. The scope is not a tenant for any person. On the first owner claim the copied rows move into the owner's scope, except extensions and extension storage: since 0010 the owner gets a seeded built-in row in the new tenant, and the maintenance extension rows stay for maintenance code.

## The claim flow

The only identity input is the Remote-User subject that the front proxy middleware verified. `db::scoped::resolve_or_claim` looks it up in `users.subject`, then reads the tenant from `tenant_members`. A subject resolves to exactly one user row and one tenant, or the request fails.

- A request with no subject never claims. The front proxy middleware rejects it, and the scoped module rejects a blank subject again before any write.
- On an unclaimed install (no owner row), the first verified subject claims the install as owner. The claim runs in one immediate SQLite transaction: it creates the user with the owner role, creates the tenant, adds the membership and adopts the maintenance rows. Two requests cannot both claim.
- After the window closes, a new verified subject joins automatically as a normal member with its own tenant. The owner row is not changed.
- No tenant is ever read from a header, a query string or a request body. The proxy proves who the person is; the stored user row decides what they can reach.

## The scoped write rule

`src-tauri/src/db/scoped.rs` is the one scoped data access module for the web surface. Every statement there that touches a user-owned row binds the resolved scope in the same statement as the read or write, for example `WHERE tenant_id = ?1` or `ON CONFLICT(tenant_id, title_id)`.

`POST /api/invoke` resolves the scope once from the request extension and hands it to the command. The dispatch commands for settings, library, continue and history use only this module. A tenant or user id in the request arguments is never read.

Cross-tenant targets answer as not found, never as forbidden. `library_remove` deletes only a row in the caller's tenant and returns a NOT_FOUND error when the row belongs to someone else, so row existence is not revealed.

The named bypass is the copied desktop core: `db::library`, `db::media`, `db::extensions`, `db::stremio` and the services built around them. They are maintenance code. The axum router never calls them, and they operate in the reserved maintenance scope. `AppState::new` also installs built-in extension rows for every existing tenant at server startup, and the owner claim and member join install them for a new tenant; that is setup, not a web request.

## The console path

Role changes happen only on the server host, through the binary itself:

```
marquee-self-hosted console set-role --subject <subject> --role <owner|member>
```

The server checks for this subcommand in `src-tauri/src/main.rs` before it builds the web router, and `src-tauri/src/server/console.rs` opens the SQLite file directly. It is never mounted on the axum router. Giving someone the owner role transfers it from the current owner in one transaction. Removing the last owner is refused, so the claim window cannot reopen.

## What stays global

Shared metadata is not tenant-owned and stays global: `titles`, `external_ids`, `seasons`, `episodes`, `providers`, `offers`, `sources`, `api_cache` and `anime_entry_map`. Cached `media_items` rows are reached through a tenant-owned media server. Stremio log rows stay tied to their globally unique parent id. Extension logs are tenant-owned since 0010: they carry `tenant_id` and a composite foreign key to `(tenant_id, id)`.

The TMDB credential and the front proxy proof secret are service configuration, not user identity, so they stay global. There is no email or password on a user row.

## Verification

Run from `REPO_PLACEHOLDER\src-tauri` on 2026-12-10:

```
cargo test
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
```

Results in this session:

- `cargo test`: 507 passed, 0 failed, 2 ignored (the two live-service smoke tests), exit code 0.
- `cargo fmt --all -- --check`: exit code 0.
- `cargo clippy --all-targets -- -D warnings`: exit code 0.

The new tests are in `db::scoped` (first claim, no-subject no-claim, second subject joins as member, household shape, settings scoping, library scoping, cross-tenant not found, progress and history scoping, console role transfer, console validation, reserved maintenance subject), in `server::console` (argument parsing, missing database), and in `server::tests` (role commands are not on the web surface, settings written by one subject are not visible to another).

## Known limits

- Secret store key names still have no user component. Media server ids are globally unique and the database rows are scoped, but namespacing secrets per user is later work.
- Proxy sessions are still keyed by server id only.
- Resolution refuses a subject that has more than one tenant membership. The schema allows a household tenant; choosing among several memberships would be a later code change.
- Stremio diagnostic logs are not tenant-scoped. Extension logs are tenant-scoped in the schema since 0010, but runtime extension paths still write under the maintenance tenant until their commands get web routes.
- No OIDC, no mTLS, no application session and no release are part of this slice.
