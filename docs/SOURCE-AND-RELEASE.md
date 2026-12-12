# Source and release

This note records where the Marquee Self-Hosted source lives and how releases will work. Marquee Self-Hosted is a separate self-hosted, multi-user product for a homelab. It is not a refactor of the Marquee desktop app.

## Source

- The code folder is `REPO_PLACEHOLDER`.
- The private remote is `https://github.com/graynb25/marquee-self-hosted.git`.
- The repository is private.
- For now, commits are local only, under graynb25, with no reply email configured or recorded. No email address goes into any file.
- The local repository uses SHA-256 object format to match the private remote.
- The `.opencode` folder is untracked and must stay untracked.
- The owner will add About and topics to the repository later.
- No push, tag or publish happens without an owner instruction. The owner authorized the first docs push on 2026-12-10.

## Releases

- Releases use the marquee-releases repository.
- The sibling publishes there alongside the desktop releases, with separate sibling assets under distinct names and versions.
- The sibling never reuses the desktop `latest.json` feed or the desktop signing key. It never overwrites the desktop feed or key.
- No release exists yet. No tag has been made. Starting a release waits for an owner instruction.

## Current state

21 slices accepted and pushed to the private repo, latest `aca70bd` on `origin/main`. 12 local unpushed commits through `eb28441` cover native playback, the extension web API and the final real playback proof. No release, tag, image or publish exists. The extension web API plan is complete, and a real Iron Man movie played through the product Play button. The private repo is `graynb25/marquee-self-hosted`; the release repo `graynb25/marquee-releases` has nothing published.
