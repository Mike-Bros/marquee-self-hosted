# Product Charter

## Product goal

Marquee Self-Hosted is a separate self-hosted, multi-user product for a homelab. People run it on hardware they control, and one front proxy does sign in for its users. It is a separate product, never a refactor of the Marquee desktop app.

## Starting state

The code folder `REPO_PLACEHOLDER` held only `.opencode` when this slice started: no product code and no git repository. The lead session for this work is `SESSION_PLACEHOLDER`.

## Approved decisions

Recorded from owner decisions on 2026-12-10.

- Separate product, not a desktop refactor. Work happens only in this code folder, never in the Marquee desktop repo.
- Identity is Remote-User first. One front proxy does sign in. Identity headers are trusted only with proof from that proxy, such as a shared secret or mTLS. A stable subject key keeps a later OIDC move cheap. OIDC is deferred, not rejected.
- Releases use the marquee-releases repository with separate sibling assets under distinct names and versions. The sibling never reuses the desktop `latest.json` feed or the desktop signing key.
- Local commits only, under graynb25, with no reply email configured or recorded. No email address goes into any file. The repository is private.
- No push, tag or publish without owner instruction. The owner authorized the first docs push on 2026-12-10.

## Current state

21 slices accepted and pushed to the private repo, latest `aca70bd` on `origin/main`. 12 local unpushed commits through `eb28441` cover native playback, the extension web API and the final real playback proof. No release, tag, image or publish exists. The extension web API plan is complete, and a real Iron Man movie played through the product Play button. The private repo is `graynb25/marquee-self-hosted`; the release repo `graynb25/marquee-releases` has nothing published.
