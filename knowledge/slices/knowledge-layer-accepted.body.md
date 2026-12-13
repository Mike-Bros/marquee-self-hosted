The knowledge layer gives this project a local evidence store, a typed claim graph and graph plus keyword retrieval beside the vault. It follows the augur design that the lead relayed.

## What changed

- `tools/knowledge/knowledge_layer.py` and `tools/knowledge/source_checks.py`: standard library only, no network call, store at `.knowledge/knowledge.db` which is git ignored.
- `docs/KNOWLEDGE-LAYER.md`: architecture, claim format, manifest helper, validator gate and the embeddings gap.
- `vault-note.ps1`: refuses secrets, tokens, cookies, URLs, email addresses, absolute paths and em dashes in new note content, and links one claim manifest per note.
- `SKILL.md`: every accepted slice emits exactly one claim, and a nonzero validator exit blocks done.

## Claim and gate

One claim per slice, format `key|subject|predicate|value|unit|confidence|source|check`. The source is a repository-relative file. The validator re-reads it, re-derives the value and compares. A mismatch or an unverifiable result exits nonzero and blocks done.

## Boundaries

No commit, push or release in this slice. The store stays local and holds no secret. Embeddings are absent because no local model exists; the `status` command reports the exact gap.

Related canon notes: [[Marquee Self-Hosted delivery contract]], [[Marquee Self-Hosted vault bridge]], [[Marquee Self-Hosted project docs]].
