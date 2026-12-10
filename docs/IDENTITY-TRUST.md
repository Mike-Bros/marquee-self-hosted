# Identity and trust

This note records the identity and trust contract for Marquee Self-Hosted. Marquee Self-Hosted is a separate self-hosted, multi-user product for a homelab. It is not a refactor of the Marquee desktop app. This is a contract document: it records decisions and boundaries, not implementation code.

## Identity model

- Identity is Remote-User first. The front proxy signs the user in, and the app takes the authenticated user from the Remote-User header. This is the selected first mode, recorded as decided, not as a recommendation or an open choice.
- One front proxy does sign in. There is exactly one trusted entry point, and it is responsible for authenticating the user.

## Trust rules

- Identity headers are trusted only with proof from that proxy, such as a shared secret or mTLS. A header on its own is not proof: anything that can reach the app could set the same header.
- The proof is what binds a request to the front proxy. Shared secret and mTLS are the accepted examples of that proof.
- A stable subject key keeps a later OIDC move cheap. The app records each user under a stable subject key, so a later change of sign in mechanism does not change who the user is in stored data.

## OIDC

- OIDC is deferred, not rejected. It is not the first mode, and no OIDC work is selected now.
- Nothing in this contract prevents a later move to OIDC. The stable subject key is what keeps that move cheap.

## Network exposure

- The app port is not directly exposed. It is reachable only through the front proxy.
- Therefore the app is not reachable without the front proxy sign in path.

## Boundaries

- This document contains no secret value and no credential. The shared secret or certificate material is configured outside the repository.
- No OIDC provider, client or flow is selected by this document.
- No product code and no auth code exist yet.

## Current state

No product code and no auth code exist yet. This note adds only this document.
