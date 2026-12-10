# Delivery contract

This note records how work is delivered and checked for Marquee Self-Hosted. Marquee Self-Hosted is a separate self-hosted, multi-user product for a homelab. It is not a refactor of the Marquee desktop app. This is a contract document: it records delivery rules, not implementation code.

## When a slice is done

- A slice is done only when the repository document, the vault note and a readback of both exist. A write on its own is not proof.
- The readback covers the repository document in full, the vault note in full, the index entry and the hub row.
- One vault note is written for each accepted slice. A speculative note is never written for work that is not accepted.

## Vault first

- Vault first: grep `index.json` in the vault folder `VAULT_PLACEHOLDER` before citing or writing any fact.
- Check the `updated` date and the `source` field of a note before relying on it.
- Use the vault helper at `REPO_PLACEHOLDER\.opencode\skills\marquee-selfhosted-orientation\vault-note.ps1` to create the note, its index entry and its hub row.
- Run the helper with `-DryRun` first. Review the planned note, index and hub actions. Then apply the same plan without `-DryRun`.
- Do not overwrite an existing note to make a slice look done. The helper refuses an overwrite with different content unless `-Force` is used, and `-Force` is not part of a normal slice.
- After applying, read back in full: the note, its index entry and its hub row in `00 Index.md`. Check `updated` and `source` on the note and the index entry.

## Evidence

- Judge evidence from artifacts that were read back, such as files, notes, index entries, hub rows, logs and screenshots.
- Never judge completion from a process start, a test exit code on its own, or a commit subject.
- Do not claim a check passed unless that check was actually run in the session making the claim.
- State plainly which checks were actually run and what could not be verified.

## Delivery rules

- Do not weaken a check or disable a feature to make work look done.
- Review every diff for weakened checks or disabled features before accepting it.
- Hand implementation work to child sessions. The lead session briefs the work, checks the returned proof against artifacts, and accepts or rejects it. The lead does not carry implementation work itself.
- Work happens only in this code folder. This product is never developed as a refactor of the Marquee desktop repository.

## Boundaries

- No token, key, cookie, personal server URL or secret value goes into any file, log, note or chat message. This document contains no secret value and no email address.
- No em dashes anywhere: code, comments, documents, interface copy, notes or commit messages.
- No emoji in app chrome.
- No push, tag or publish happens without an owner instruction.

## Current state

No product code and no release exist yet. This note adds only this document.
