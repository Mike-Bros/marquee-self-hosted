# Release v0.1.0

This document records release v0.1.0 and the final live verification that preceded it on 2026-12-12. No secret value, credential, token or personal server URL is recorded here.

## Release state

- Release v0.1.0 exists on `graynb25/marquee-self-hosted`. It is not a draft and it is not a prerelease.
- Tag `v0.1.0` points at `0c29e976fb735303085f2386b64b49e077d073f800d3a67b739d9b79768cfb84`.
- At the start of this writeback, local `main` and remote `main` were both at `0c29e97`.
- `301cb8c` is the parent of `0c29e97`, the release commit. `0c29e97` added only `docs/RESIDUAL-VERIFICATION-PLAN.md`.
- This writeback creates or edits no tag and no release.

## Image asset

- Asset name: `marquee-self-hosted-0.1.0-linux-amd64.tar`
- Size: 217,043,968 bytes
- SHA-256: `438B3F0694819375CE745A6207AFF2B1B573AA7744AF89D0069B23B5D083BFCB`
- The asset loads with `docker load`.
- The image passed a smoke test: 401 without front-proxy proof and 200 with front-proxy proof, with no published ports.

## Final live verification

The final live verification ran on code built from HEAD `301cb8c`, using the same data directory and the same `APP_SECRET_KEY` configuration, so the saved Jellyfin and Plex connections stayed valid. Both servers stayed connected by presence flags only. No credential value is recorded here.

The numbers in this section are the evidence reported by that final verification run. This writeback worker did not rerun the live servers or the browser passes, and no claim below is presented as a check run in this writeback session.

- Gate rechecked: direct `/healthz` returned 401, and the same request through the proof proxy returned 200.
- Jellyfin posters used the same-origin path form `/media/<server>/Items/<id>/Images/Primary`. They returned 200 with `image/jpeg`. At capture, 11 had loaded and 0 were broken, with more lazy loads pending.
- Plex posters used the same-origin path form `/media/<server>/library/metadata/<id>/thumb`. They returned 200 with `image/jpeg`, and all loaded.
- Detail pages showed a 1280 backdrop and a 300 cover for a Jellyfin film, 10 media images with five 640 px episode thumbnails for a Jellyfin series, and a 1280 backdrop plus a 720 cover for Plex.
- Jellyfin playback of Arrietty advanced from 10.02 to 17.0 s, with `readyState` 4 and `video.error` null. It reopened from 17.05 s and advanced to 19.82 s.
- Plex direct play advanced from 10.07 to 17.03 s, with `readyState` 4 and `video.error` null. It reopened from 17.2 s and advanced to 20.2 s.
- Continue watching showed real Jellyfin and Plex items with saved positions.
- Connected Jellyfin and Plex surfaces showed no Preview data notice and no demo notice, while the genuine demo catalogue on Home stayed labelled.
- No page errors occurred in the final passes.
- Earlier pre-final evidence showed the broken external image host blocked with `ERR_BLOCKED_BY_ORB`. The same-origin `/media/` artwork guard recorded in `docs/MEDIA-ARTWORK-URLS.md` fixed that path, and the final passes above used same-origin artwork.
- The verification worker did not re-run connect or private-network denial flows. No credentials were available for those flows, and validation was not weakened to substitute for them.

## Earlier accepted slices in this release

- `docs/CONTINUE-WATCHING-AND-DEMO-LABELS.md`: tenant-scoped Continue watching for media-server items and backend-aware demo labels.
- `docs/MEDIA-ARTWORK-URLS.md`: same-origin `/media/` artwork guard so front-page Jellyfin and Plex cards use proxy artwork.
- `docs/RESIDUAL-VERIFICATION-PLAN.md`: plan for the four remaining verification items, for 2026-12-13.

## Non-blockers, limits and unverified residuals

- The four residual items in `docs/RESIDUAL-VERIFICATION-PLAN.md` remain planned for 2026-12-13. They were not implemented on 2026-12-12.
- No claim is made about a real public Stremio addon.
- No claim is made about a real Cloudflare challenge.
- No claim is made about headless PiP exit.
- No claim is made about a stored-title offer.
- The connect and private-network denial flows were not re-run in the final verification, as recorded above.
- Jellyfin poster counts were captured with more lazy loads pending, as recorded above.

## Scope of this writeback

This writeback adds only this document in the repository, alongside one new sibling vault note in the sibling vault. No code was changed by this writeback. No other repository document was changed by this writeback. The desktop repository and the Marquee vault were not changed by this writeback.
