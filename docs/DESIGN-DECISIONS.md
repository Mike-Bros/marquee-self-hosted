# Design decisions

Marquee Self-Hosted is a separate self-hosted, multi-user homelab product. It is not a refactor of the Marquee desktop app.

This document records six design decisions that the owner adopted on 2026-12-10 from the six questions in `docs/IDENTITY-AND-ISOLATION-DESIGN.md`. For the reasoning behind each question, read that document.

These decisions sit on the decided Remote-User first identity. One front proxy does sign in. Identity headers are trusted only with proof from that proxy, such as a shared secret or mTLS. The app port is not directly exposed.

## The six adopted decisions

1. **After the claim window closes, a new verified subject joins automatically as a normal member.** Adopted owner decision, 2026-12-10. In plain words: once the first owner has claimed the install, a new person who signs in through the verified front proxy becomes a normal member on their own. No separate approval step is added for joining.
2. **A one-time claim code is not required.** Adopted owner decision, 2026-12-10. In plain words: the front proxy user list is enough. The first owner claim does not ask for a one-time code printed on the server console.
3. **The first tenant shape is one tenant per user.** Adopted owner decision, 2026-12-10. In plain words: each user starts with their own tenant. The schema still must not assume that shape, so a household or group tenant later needs no migration.
4. **The app creates no session of its own.** Adopted owner decision, 2026-12-10. In plain words: the app trusts the front proxy on every request. The stable subject key keeps a later OIDC move cheap, and OIDC stays deferred.
5. **A local console command on the server host may change an owner or a role.** Adopted owner decision, 2026-12-10. In plain words: changing an owner or a role is a local operator action on the server host only. No web route may do so, not even for the owner.
6. **Cross-tenant targets always answer as not found.** Adopted owner decision, 2026-12-10. In plain words: when someone reaches for a row in another tenant, the answer is not found. A forbidden answer is not used, so row existence is not revealed.

## Current state

Product code still waits for an owner instruction. No release is started by these decisions, and no OIDC work is started. No tag is created.

## Boundaries

- This document contains no secret value, credential, personal server URL or email address.
- No product code and no auth code are written by this document.
- No OIDC work, release or tag is part of these decisions.
