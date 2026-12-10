# Identity and isolation design

Marquee Self-Hosted is a separate self-hosted, multi-user product for a homelab. It is not a refactor of the Marquee desktop app. This document is a design proposal, not implementation. It describes how the adopted papyrus pattern set fits the decided Remote-User first identity. No auth code is written or selected here.

`docs/IDENTITY-TRUST.md` remains the contract for the identity base. This document adds the isolation patterns around it and records where the papyrus model does not carry over.

## How to read the labels

- **Adopted**: a decision the owner already made. It is not reopened here.
- **Proposal**: a design choice in this document that needs owner sign off. It is not a decision yet.
- **Deferred**: deliberately out of scope now.

The owner chose the Recommended set of papyrus patterns on 2026-12-10. The set is adopted. How each pattern is expressed in this product is mostly still a proposal.

## The decided identity base (Adopted)

From `docs/IDENTITY-TRUST.md`:

- Remote-User first. One front proxy does sign in, and the app takes the authenticated user from the Remote-User header.
- Identity headers are trusted only with proof from that proxy, such as a shared secret or mTLS.
- A stable subject key keeps a later OIDC move cheap.
- OIDC is deferred, not rejected.
- The app port is not directly exposed.

The pattern set below sits on that base. It does not replace it.

## The adopted papyrus pattern set (Adopted, owner 2026-12-10)

1. Multi-tenant from the first migration.
2. A first-account claim window.
3. An owner role not settable from the web.
4. Service credentials separate from user identity.
5. One scoped write path for user rows.
6. Reverse proxy as first-class config.

## How each pattern fits Remote-User first

### 1. Multi-tenant from the first migration

**Adopted pattern.** The landing shape described below is a **Proposal**.

What papyrus does: its configuration says the data model is multi-tenant regardless of deployment mode, and user-owned tables carry a user key with foreign keys and composite indexes. Papyrus did not do this in its first migration: tenancy columns were added later in `2026_09_29_000001_add_tenancy_columns_to_users_table.php`. The adopted pattern is the corrected lesson, not a copy of that history.

How it fits Remote-User first: the proxy supplies a subject, and the app maps that subject to exactly one user row and one tenant. A tenant is never taken from a request header, query string or body. The proxy proves who the person is; the stored user row decides what they can reach.

**Proposal (needs owner sign off):**

- Migration one creates the tenant table and puts the tenant key on every user-owned table. There is no nullable tenant and no default tenant.
- A user row holds a stable subject key with a global unique constraint. The subject key is the only identity value accepted from the proxy path.
- Tenant is the isolation boundary. User is the attribution inside it. For a homelab the first shape can be one tenant per user, but the schema does not assume that, so a household or group tenant would not need a migration later.
- Composite unique keys and indexes start with the tenant key.
- Cross-tenant reads and writes answer as not found rather than as forbidden, so they do not reveal that another tenant's row exists.

### 2. A first-account claim window

**Adopted pattern.** The claim rules below are a mix of adopted intent and **Proposal** detail.

What papyrus does: registration is open only while no account exists. A lock serialises the claim, a second lock serialises the owner decision, and the earliest account becomes the install owner. The role is written by that claim, not by the request. The desktop code also refuses to delete the last account, with the stated reason that deleting it would leave the install with no owner and let the sign-up form claim it again.

How it fits Remote-User first: there is no registration form. The proxy is the sign in. The claim window is the first request that arrives through the verified proxy path with a Remote-User subject while the install has no owner. That request creates the owner row and closes the window in one transaction.

**Who becomes install owner when the first signed in user arrives:** the first subject that completes a verified proxy request on an unclaimed install. If the operator signs in first, the operator is the owner. If another person the proxy accepts arrives first, that person is the owner, because the proxy let them in. That is the honest consequence of trusting one front proxy, and it is recorded here rather than hidden.

**Proposal (needs owner sign off):**

- The claim is atomic: a durable install state row records the claim, a transaction writes the owner once, and a unique owner constraint makes a second owner impossible.
- A request with service credentials but no subject never claims.
- The last owner cannot be deleted, so the claim window cannot reopen by emptying the user table.
- Optional extra guard: a one-time claim code printed on the server console and required from the first user. This narrows who can claim when the proxy's user list is broader than the household. It adds a secret to the setup flow, so it needs an explicit yes or no.

After the window closes, a new subject is not an owner. Whether a new subject becomes a member automatically or is refused until the owner adds them is an open question in the last section.

### 3. An owner role not settable from the web

**Adopted pattern.** The role change path below is a **Proposal**.

What papyrus does: the user model's fillable fields exclude the role. The first-account claim writes the owner role, and only a console flag can add another owner. The install owner check reads the stored role. No product web route was found that changes it.

How it fits Remote-User first: the proxy proves identity, not authority. Authority comes from the stored user row. A header that claims a role is ignored, and no request field reaches the role column.

**Proposal (needs owner sign off):**

- The web surface has no role field, no promote or demote route, and no owner transfer screen. Even the owner cannot change a role from the web.
- The only web write of the owner role is the unparameterised claim. It is a consequence of the claim, not a choice posted by the caller.
- Role changes happen only through a local operator action on the server host, such as a console command, or through direct maintenance.
- Roles are a closed set, and the set is small.

### 4. Service credentials separate from user identity

**Adopted pattern.** The storage rules below are a **Proposal**.

What papyrus does: its Suwayomi login, AniList client secret and application key are deployment configuration, not user accounts. The Suwayomi token stays on the server, and the browser never holds it. Per-user AniList authorization is stored against the user row instead. The two kinds of credential are not the same thing.

How it fits Remote-User first: there are three distinct classes, and mixing them is the failure this pattern prevents.

- Proxy proof: the shared secret or mTLS material that proves a request came from the front proxy. It identifies no person.
- Service credentials: database access and any internal service login. They belong to a machine or a service, never to a person.
- User identity: the stable subject key from the proxy, resolved to one user row.

**Proposal (needs owner sign off):**

- A service credential never creates a user, a session or an owner. It cannot claim the install.
- No service account appears in the user list or owns user data.
- Proxy proof alone is refused for user work, because it carries no subject.
- Service credentials rotate independently of users, and they are stored outside the repository in deployment configuration.
- User rows carry no password, no mail address, no two factor secret and no service token.

### 5. One scoped write path for user rows

**Adopted pattern.** The module boundary below is a **Proposal**.

What papyrus does: every user-owned model extends one base class. A global scope restricts queries to the signed-in user, the user key is not mass assignable, creating a row fills the owner from the authenticated context, and an explicit named method is required to act for another user. That is the shape of a single scoped path.

How it fits Remote-User first: identity is resolved once at the edge of the request. The write path receives the resolved user and tenant, never raw headers, and never a caller-supplied user or tenant id.

**Proposal (needs owner sign off):**

- One data access module owns writes to user-owned rows.
- It applies the tenant scope in the same statement as the write, so a check and a write cannot be separated.
- A bypass is named, restricted to maintenance, and unreachable from the web.
- Reads use the same scope.
- A handler that reaches the database outside this module is a review failure.

### 6. Reverse proxy as first-class config

**Adopted pattern.** The configuration shape below is a **Proposal**.

What papyrus does: the trusted proxy list is empty by default, so loopback installs ignore forwarded headers. Forwarded headers are trusted only when the operator sets the list. Its Docker documentation has a section on running behind Nginx, Caddy or Traefik and raises the upload limit there. That trust is about scheme and host for URL generation, not about who the user is.

How it fits Remote-User first: Marquee goes further, because the proxy is the sign in. Proxy trust is a deployment decision with proof, never a default.

**Proposal (needs owner sign off):**

- Proxy configuration is a required, documented product input: trusted proxy address or network, proof mode (shared secret header or mTLS), subject header name, optional display name header, and bind address.
- Startup validation fails closed. No trust list means no proxy trust. A non-loopback bind without proxy configuration refuses to start. A missing or wrong proof refuses the request.
- The app binds to loopback by default, and the app port is never published directly.
- Forwarded scheme and host are trusted only from the same trusted proxy, on the same request as the identity proof.
- The configuration holds no secret value in the repository. Secret material comes from deployment configuration.

## Proposed request flow (Proposal, needs owner sign off)

1. A request arrives from the front proxy.
2. The app checks the proxy proof. No proof, no identity.
3. The app reads the subject header. No subject, no user work.
4. The app resolves the subject to a user row and tenant.
5. If the install is unclaimed, the claim runs once and closes the window.
6. The handler runs with the resolved identity.
7. Writes go through the one scoped write path.

## What the papyrus model does not carry over

- Papyrus is a single-install desktop app with a local SQLite database. Marquee Self-Hosted is a server product behind a front proxy. Papyrus's local-first assumptions do not carry over.
- Email and password are papyrus's primary sign in, with passkeys and two factor around them. Marquee does not adopt that. Remote-User first is the decided sign in.
- The papyrus user table fields for password, email verification, remember token, two factor secrets, status and storage quota do not carry over. Quotas and moderation were documented in papyrus but are not adopted here.
- Papyrus has single, shared and public deployment modes. Marquee does not adopt shared and public as identical modes, and does not need a mode switch to be multi-user.
- The Suwayomi dependency does not carry over.
- Desktop packaging does not carry over.
- Papyrus's tenancy retrofit is a lesson about ordering, not a model to copy. Marquee starts multi-tenant in migration one.
- Trusting forwarded headers for URL generation is not the same as authenticating a user through Remote-User. Marquee needs proof of the proxy itself.

## Deliberately deferred

- **OIDC**: deferred, not rejected. The stable subject key keeps the later move cheap. No OIDC provider, client or flow is selected.
- Email and password login, passkeys, two factor, password reset and mail.
- Quotas, moderation, abuse controls and public access modes.
- Invitations, user management screens and audit logging.
- Owner transfer and demotion in any interface. A local operator path is only a proposal.
- Application sessions. Per-request proxy trust is the starting point. If sessions are added later they must bind to the subject key.
- Tenants shared by several users.
- Suwayomi integration and desktop packaging.

## Papyrus inspection record

Read only, on 2026-12-10. No papyrus file was changed.

Inspected in the PHP application at `PATH_PLACEHOLDER`:

- `config/papyrus.php`: deployment mode descriptions, the multi-tenant data model statement, the trusted proxy setting, service credentials for Suwayomi and AniList.
- `app/Providers/AppServiceProvider.php`: trusted proxies are applied only when configured.
- `app/Actions/Fortify/CreateNewUser.php`: role and status are absent from account creation, and the owner claim is serialised around the account write.
- `app/Support/Registration.php`: the claim lock, the owner lock, the earliest account rule and the statement that no request field reaches the owner parameter.
- `app/Models/User.php`: fillable fields exclude the role, and install ownership reads the stored role.
- `app/Models/Concerns/OwnedModel.php`: the global user scope, non mass assignable user key, explicit cross-user creation and explicit per-user scope.
- `database/migrations/0001_01_01_000000_create_users_table.php` and `database/migrations/2026_09_29_000001_add_tenancy_columns_to_users_table.php`: tenancy arrived after the first migration.
- `docs/DOCKER.md`: the reverse proxy section and the trusted proxy instruction.

Inspected in the papyrus desktop checkout at `REPO_PLACEHOLDER\papyrus`:

- `crates/db/src/auth.rs`: the first account exists only when the user table is empty, it is written as owner, and the last account cannot be deleted.
- `crates/db/src/schema_1_5_9.sql`: the user table role, status and quota columns, and per-user scoping across user-owned tables.
- `crates/db/src/tour.rs`: install ownership is the stored owner role.
- `apps/desktop/src-tauri/src/commands.rs`: the install owner gate, and role writes only in test code.
- `docs/desktop-contract.md`: the first account is the install owner and is created only when the user table is empty.

Could not be verified:

- Quota and moderation enforcement in papyrus end to end. The columns and mode text exist, and only a quota read helper was found. They are therefore recorded as documented but not proven implemented, and they are not adopted.
- Service credential storage and rotation at runtime, beyond the configuration I read.
- Every middleware order and every web write path. I read representative files, not the whole tree.
- Any running behaviour. I did not run papyrus, and I ran no multi-user deployment or auth test.
- Whether a hidden route can change a role. I searched and found none, but I did not exhaust every route.

## Open questions for owner sign off

1. After the claim window closes, does a new verified subject become a member automatically, or is it refused until the owner adds it? The first option is simpler for a homelab. The second gives the owner control when the proxy's user list is broader than the household.
2. Is a one-time claim code required for the first owner, or is the proxy's user list enough?
3. Is the first tenant model one tenant per user, or can a tenant hold several users from the start?
4. Should the app create its own session, or trust the proxy on every request?
5. Which local operator path, if any, may change an owner or a role?
6. Should cross-tenant targets always answer as not found, or is a forbidden answer acceptable where the existence is already public?

## Boundaries

- This document contains no secret value, credential, personal server URL or email address.
- No product code and no auth code are written by this document.
- No OIDC work, release or tag is part of this design.

## Current state

This is a design proposal only. The adopted patterns and the decided identity base are recorded. The landing shapes remain proposals until the owner signs them off.
