# Knowledge layer

Status: local slice. No network access, no vault edits by the tool, no change to
the application code. This document is the architecture, the claim format, the
validator gate and the proved versus gap split for the machine layer that sits
beside the Obsidian vault.

## 1. Why this layer exists

The vault is a good human map: short distilled notes, a machine index and a hub
topic map. It is not an evidence store. It has no content hash, no append-only
record, no typed relation and no automated check that a number in a note still
matches the file it came from. A note can quietly go stale, and two notes can
state different values without anything noticing.

The layer keeps the vault as the human-facing layer and adds three machine
layers in this order:

1. An immutable evidence store with provenance and content hashes.
2. A typed graph with `proves`, `contradicts`, `supersedes` and `named_by`.
3. Local semantic retrieval, with embeddings only after provenance works.

A neural layer without provenance would make confident wrong claims faster.
This slice proves layers one and two, adds graph plus keyword retrieval, and
records the exact embedding gap instead of downloading a model.

## 2. What exists today

| Layer | Location | Role |
|---|---|---|
| Vault folder | the configured vault root, project folder `Marquee Self-Hosted Project` | Notes, `index.json` and `00 Index.md` |
| Tool | `tools/knowledge/knowledge_layer.py` | CLI, store, claims, graph, validator, retrieval, slice helper, status |
| Source checks | `tools/knowledge/source_checks.py` | Read only checks over repository files |
| Tests | `tools/knowledge/test_knowledge_layer.py` | Eight standard library tests |
| Slice manifests | `knowledge/slices/*.json` and `*.body.md` | One typed claim per accepted slice |
| Evidence store | `.knowledge/knowledge.db` | Local SQLite database, git ignored |
| This document | `docs/KNOWLEDGE-LAYER.md` | Architecture and gate |

The repository is authoritative for code and evidence. The vault is
authoritative for the distilled sibling facts.

## 3. The three machine layers

### 3.1 Layer one: immutable evidence store

The tool is Python standard library only. The default store is
`<repo>/.knowledge/knowledge.db`, which is git ignored. The schema has five
core tables.

| Table | Purpose |
|---|---|
| `evidence` | One row per exact byte sequence ingested |
| `claims` | One row per structured claim, with source provenance |
| `validations` | One row per check result against one claim |
| `entities` | Typed graph nodes |
| `relations` | Typed edges between entities |

`evidence` records `sha256`, `kind`, `source_path`, `source_rel`, `title`,
`content`, `byte_size`, `line_count`, `collected_at`, `source_mtime`,
`commit_sha`, `supersedes_evidence_id`, `superseded_by`, `status` and
`meta_json`. The SHA-256 is over the exact file bytes. Re-ingesting the same
bytes returns the existing row and adds nothing. A changed file creates a new
row, marks the old row `superseded` and records `supersedes_evidence_id`. The
old content is never updated.

Triggers enforce this in SQLite:

- `evidence_content_immutable` aborts an update to any content or provenance
  column.
- `evidence_no_delete` aborts a delete.
- `claim_content_immutable` aborts an update to claim content.
- `claim_no_delete` aborts a delete.

Only `status`, `superseded_by` and `supersedes_claim_id` can change after
insert. Those are append-only corrections, not overwrites.

Repository docs and slice manifests record the last commit that touched the
path and whether the worktree copy was dirty at ingest time. Vault notes have no
commit because the vault is not a git repository; they record the file mtime and
the ingest timestamp instead.

### 3.2 Layer two: typed graph

`rebuild_graph` derives the graph deterministically from active evidence,
claims and validations. It is safe to run after every ingest.

Entity types:

| Type | Example key | Source |
|---|---|---|
| `note` | `note:marquee-self-hosted-vault-bridge` | Vault note, hub, repo doc or slice |
| `claim` | `claim:17` | One stored claim |
| `mechanic` | `mechanic:knowledge` | Claim key prefix |
| `session` | `session:validation:...` or `session:<slice-id>` | Validation run or slice |
| `commit` | `commit:55216b3` | Commit hashes cited by a note |

Relations:

| Relation | Meaning |
|---|---|
| `proves` | A note, slice session or validation session supports a claim |
| `contradicts` | A validation measured a different value |
| `supersedes` | A newer evidence record or claim replaced an older one |
| `named_by` | An entity is named by a note, or a claim is sourced by a note |

The graph can be inspected by entity and relation, for example
`graph --entity "mechanic:knowledge" --relation named_by`.

### 3.3 Layer three: retrieval

Retrieval is graph plus keyword now. SQLite FTS5 indexes the full evidence text.
The query path:

1. Tokenize the task query and drop stopwords.
2. Rank evidence by FTS5 bm25 and token coverage.
3. Rank claims by token matches in `claim_key`, subject and quote, by
   confidence and by an attached validation.
4. Expand one graph hop from the matching claim and named entities.
5. Print evidence excerpts, grouped claims with provenance and validation
   flags, matching entities and graph edges.

No embeddings are used. `status` checks for a local runtime and model cache and
reports the exact gap. Nothing is downloaded. Retrieval stays graph plus
keyword until a local model is installed.

## 4. Claims

### 4.1 One claim per slice

Every accepted slice emits exactly ONE machine-readable claim. The slice helper
refuses zero claims and refuses more than one. The claim is stored in
`knowledge/slices/<slice-id>.json` and is readable by both a person and a
machine.

### 4.2 Claim format

The CLI takes one claim spec with eight pipe separated fields:

```text
key|subject|predicate|value|unit|confidence|source|check
```

Example:

```text
knowledge.layer.tests|Knowledge layer tests|count|8|tests|proven|tools/knowledge/test_knowledge_layer.py|occurrences:def test_
```

| Field | Meaning |
|---|---|
| `key` | Stable dotted claim key |
| `subject` | What the value is about |
| `predicate` | Usually `count` |
| `value` | Expected numeric or text value |
| `unit` | Unit of the value |
| `confidence` | `proven`, `owner-rule`, `asserted`, `inferred` or `unknown` |
| `source` | Repository-relative path to a real, existing file |
| `check` | How the validator re-derives the value |

The source path must exist when the manifest is written. An absolute path, a
path that escapes the repository and a missing file are refused. The tool
measures the check immediately and refuses to write a claim that does not match
the source, so a claim cannot be invented.

### 4.3 Checks

| Check | Observed value |
|---|---|
| `exists` | 1 when the file exists |
| `lines` | Number of lines in the file |
| `occurrences:<literal>` | Number of literal occurrences in the file |
| `json-entries` | Number of top-level JSON array items or object keys |
| `json-value:<dotted.path>` | Numeric or string value at a JSON path |

The literal in `occurrences` cannot contain a pipe. A check that cannot be
measured returns `missing` or `error`, never a guessed value.

## 5. Slice manifest helper

`knowledge_layer.py slice` writes one manifest and an optional body file:

```powershell
py tools/knowledge/knowledge_layer.py slice `
  --slice-id "example-slice" `
  --title "Example slice" `
  --summary "One line summary." `
  --source "Owner instruction for this slice" `
  --evidence "Validator output and test output in this session" `
  --tags "verification,example" `
  --cluster "Cluster Verification and gates" `
  --body-file "path\to\body.md" `
  --claim "knowledge.layer.tests|Knowledge layer tests|count|8|tests|proven|tools/knowledge/test_knowledge_layer.py|occurrences:def test_"
```

The manifest is idempotent: the same inputs produce the same bytes and report
`unchanged`; different content is refused unless `--force` is given. The
manifest records the exact vault helper command, which still owns the note, the
index entry and the hub row. The vault command uses no absolute path.

The manifest is ingested as a `slice` evidence record on the next `ingest`. Its
single claim is loaded with `extractor = slice-manifest-v1`, a session entity is
created and the graph links the session to the claim with `proves`.

## 6. Validator gate

The validator is a hard gate, not a report:

```powershell
py tools/knowledge/knowledge_layer.py --db .knowledge/knowledge.db ingest
py tools/knowledge/knowledge_layer.py --db .knowledge/knowledge.db validate --slice <slice-id>
```

For every selected claim the validator:

1. Resolves the claim's `source` as a repository-relative path and refuses an
   absolute path or one that escapes the repository.
2. Re-reads the actual file bytes.
3. Re-derives the value with the named check.
4. Compares it with the stored claim value.
5. Records one validation row: `match`, `mismatch` or `unverifiable`.
6. Rebuilds the graph so a match becomes a `proves` edge and a mismatch becomes
   a `contradicts` edge from the validation session.

The command exits 0 only when every selected claim matches. A mismatch, a
missing source, an unreadable source or a slice with no claim exits nonzero.
That nonzero exit BLOCKS done: correct the claim or the source, re-ingest and
re-run the validator. A claim is never marked done because a note says so.

The done criteria in the orientation skill include this gate.

## 7. Vault write-back

The vault helper is still the only write path for the note, `index.json` and
the hub row. For an accepted slice it is called with
`-ClaimManifest 'knowledge/slices/<slice-id>.json'`:

- It requires exactly one claim in the manifest.
- It checks that the manifest note id matches `-NoteId`.
- It records the manifest path in the note frontmatter as `claim:`.
- It adds one readable line to the body: `Machine claim: ...`.
- It refuses content with a secret, token, cookie, URL, email address, absolute
  path or em dash.

The workflow is `-DryRun` first, then the same plan without `-DryRun` and
without `-Force`, then a full readback of the note, the index entry and the hub
row, checking `updated` and `source`.

## 8. Embeddings gap

No local embedding runtime or model cache is installed. `status` lists each
check it made: Python modules (`sentence_transformers`, `transformers`,
`onnxruntime`, `numpy`), the `ollama` executable and the local model cache
paths. It never starts a server and never calls the network.

The gap is deliberate: retrieval is graph plus keyword until a local model is
present. Adding one later means adding a provider that reads it. The evidence
and claim tables do not change.

## 9. Privacy and boundaries

- All ingested data stays local. The database is under `.knowledge/` and is git
  ignored. The tool makes no network call.
- The tool reads repository docs, slice manifests and, when a vault root is
  configured, vault notes. It never writes to those files.
- Claims, notes and docs carry no secret, token, cookie, personal server URL,
  personal path, email address or em dash. The slice tool and the vault helper
  refuse such content.
- No application code, no credentials, no signing key and no release feed is
  touched by this layer.
- The tool does not ingest media, user data, logs with personal data or the
  application database. Only text docs, manifests and vault notes.

## 10. Reproduce

From the repository root:

```powershell
py tools/knowledge/knowledge_layer.py --db .knowledge/knowledge.db init
py tools/knowledge/knowledge_layer.py --db .knowledge/knowledge.db ingest
py tools/knowledge/knowledge_layer.py --db .knowledge/knowledge.db validate --slice knowledge-layer-accepted
py tools/knowledge/knowledge_layer.py --db .knowledge/knowledge.db query "knowledge layer validator"
py tools/knowledge/knowledge_layer.py --db .knowledge/knowledge.db graph --stats
py tools/knowledge/knowledge_layer.py --db .knowledge/knowledge.db status
py -m unittest discover -s tools/knowledge -p "test_*.py" -v
```

`ingest` reads `docs/*.md`, the root docs that exist, `knowledge/slices/*.json`
and the vault folder only when `--vault-root` is passed or
`MARQUEE_VAULT_ROOT` is set. Use `--no-vault`, `--no-repo` or `--no-slices` to
scope a run and `--db` to put the store elsewhere.

## 11. Files in this slice

- `tools/knowledge/knowledge_layer.py`: CLI, schema, ingest, claims, graph,
  validator, retrieval, slice helper and status.
- `tools/knowledge/source_checks.py`: read only source checks.
- `tools/knowledge/test_knowledge_layer.py`: eight standard library tests.
- `tools/knowledge/README.md`: short operator pointer.
- `docs/KNOWLEDGE-LAYER.md`: this document.
- `knowledge/slices/knowledge-layer-accepted.json` and `.body.md`: the slice
  manifest and the vault note body.
- `.gitignore`: adds `.knowledge/`.
- `.opencode/skills/marquee-selfhosted-orientation/SKILL.md` and
  `vault-note.ps1`: the one claim per slice rule, the validator done gate and
  the claim aware vault write path.

The database, validation reports and query outputs under `.knowledge/` are
derived local artifacts and are not committed.
