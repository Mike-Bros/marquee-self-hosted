"""Fast, self-contained tests for the knowledge layer.

Run from the repository root:
  py -m unittest discover -s tools/knowledge -p "test_*.py" -v
"""

from __future__ import annotations

import argparse
import json
import sqlite3
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import knowledge_layer as knowledge  # noqa: E402
import source_checks  # noqa: E402


NOTE_BODY = """Fixture totals: 12 test records across 3 files.

The fixture note links back to [[00 Index]] and cites no personal data.
"""

FIXTURE_MODULE = '''"""Fixture module."""

def test_alpha():
    pass


def test_beta():
    pass
'''


class KnowledgeLayerTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        self.repo = self.root / "repo"
        self.vault_root = self.root / "vault"
        self.project = self.vault_root / "Fixture Project"
        (self.repo / "docs").mkdir(parents=True)
        (self.repo / "src").mkdir(parents=True)
        self.project.mkdir(parents=True)
        (self.repo / "docs" / "TEST.md").write_text(
            "# Test doc\n\nA fixture repo claim: 1,234 test records.\n", encoding="utf-8"
        )
        (self.repo / "src" / "fixture.py").write_text(FIXTURE_MODULE, encoding="utf-8")
        (self.repo / "data.json").write_text(
            json.dumps({"items": [1, 2, 3], "value": {"count": 7}}), encoding="utf-8"
        )
        self.write_note(NOTE_BODY)
        self.write_index()
        self.db_path = self.root / "knowledge.db"
        self.conn = knowledge.connect(self.db_path)
        self.summary = knowledge.ingest(
            self.conn,
            self.repo,
            self.vault_root,
            "Fixture Project",
            include_vault=True,
            include_repo=True,
            include_slices=False,
        )

    def tearDown(self) -> None:
        self.conn.close()
        self.temp.cleanup()

    def write_note(self, body: str) -> None:
        text = (
            "---\n"
            "id: fixture-note\n"
            "title: Fixture note\n"
            "tags: [verification, fixture]\n"
            'summary: "Fixture note with claims."\n'
            'source: "fixture"\n'
            'evidence: "fixture"\n'
            "updated: 2026-12-13\n"
            "---\n\n"
            + body
            + "\nBack to [[00 Index]].\n\nCluster: [[Cluster Verification and gates]].\n"
        )
        (self.project / "Fixture note.md").write_text(text, encoding="utf-8")

    def write_index(self) -> None:
        entries = [
            {
                "id": "index",
                "title": "00 Index",
                "path": "Fixture Project/00 Index.md",
                "tags": ["index"],
                "summary": "hub",
                "source": "fixture",
                "updated": "2026-12-13",
            },
            {
                "id": "fixture-note",
                "title": "Fixture note",
                "path": "Fixture Project/Fixture note.md",
                "tags": ["verification"],
                "summary": "fixture",
                "source": "fixture",
                "updated": "2026-12-13",
            },
        ]
        (self.project / "index.json").write_text(
            json.dumps(entries, indent=2) + "\n", encoding="utf-8"
        )
        (self.project / "00 Index.md").write_text(
            "---\nid: index\ntitle: 00 Index\ntags: [index]\n"
            'source: "fixture"\nupdated: 2026-12-13\n---\n\n'
            "| Note | Path | Summary |\n| --- | --- | --- |\n"
            "| [[Fixture note]] | `Fixture Project/Fixture note.md` | fixture |\n",
            encoding="utf-8",
        )

    def claim_keys(self) -> set[str]:
        return {
            row[0]
            for row in self.conn.execute(
                "SELECT claim_key FROM claims WHERE status = 'active'"
            ).fetchall()
        }

    def slice_args(self, **overrides) -> argparse.Namespace:
        values = {
            "slice_id": "fixture-slice",
            "note_id": "",
            "title": "Fixture slice",
            "summary": "One slice.",
            "source": "fixture",
            "evidence": "fixture",
            "tags": "verification",
            "cluster": "Cluster Verification and gates",
            "body_file": None,
            "project_folder": "Fixture Project",
            "claim": [
                "fixture.tests|Fixture tests|count|2|tests|proven|src/fixture.py|occurrences:def test_"
            ],
            "force": False,
        }
        values.update(overrides)
        return argparse.Namespace(**values)

    def test_ingest_is_hashed_and_idempotent(self) -> None:
        self.assertEqual(self.summary["added"], 4)
        self.assertEqual(self.summary["unchanged"], 0)
        first_count = self.conn.execute("SELECT COUNT(*) FROM evidence").fetchone()[0]
        again = knowledge.ingest(
            self.conn,
            self.repo,
            self.vault_root,
            "Fixture Project",
            include_vault=True,
            include_repo=True,
            include_slices=False,
        )
        self.assertEqual(again["unchanged"], 4)
        self.assertEqual(
            self.conn.execute("SELECT COUNT(*) FROM evidence").fetchone()[0], first_count
        )
        self.assertIn("verification.tests", self.claim_keys())

    def test_evidence_content_is_immutable(self) -> None:
        with self.assertRaises(sqlite3.DatabaseError):
            self.conn.execute("UPDATE evidence SET content = 'tampered' WHERE id = 1")
        with self.assertRaises(sqlite3.DatabaseError):
            self.conn.execute("DELETE FROM evidence WHERE id = 1")

    def test_changed_note_supersedes_without_overwrite(self) -> None:
        before = self.conn.execute(
            "SELECT id, status FROM evidence WHERE source_rel LIKE 'Fixture Project/Fixture note.md'"
        ).fetchone()
        self.write_note(NOTE_BODY.replace("12 test records", "13 test records"))
        summary = knowledge.ingest(
            self.conn,
            self.repo,
            self.vault_root,
            "Fixture Project",
            include_vault=True,
            include_repo=False,
            include_slices=False,
        )
        self.assertEqual(summary["superseded"], 1)
        old = self.conn.execute(
            "SELECT status, superseded_by FROM evidence WHERE id = ?", (before["id"],)
        ).fetchone()
        self.assertEqual(old["status"], "superseded")
        self.assertIsNotNone(old["superseded_by"])
        new = self.conn.execute(
            "SELECT content FROM evidence WHERE id = ?", (old["superseded_by"],)
        ).fetchone()
        self.assertIn("13 test records", new["content"])

    def test_graph_and_query(self) -> None:
        entity = self.conn.execute(
            "SELECT * FROM entities WHERE type = 'note' AND key = 'note:fixture-note'"
        ).fetchone()
        self.assertIsNotNone(entity)
        relation = self.conn.execute(
            "SELECT COUNT(*) FROM relations WHERE dst_id = ? AND rel = 'named_by'",
            (entity["id"],),
        ).fetchone()[0]
        self.assertGreater(relation, 0)
        report = knowledge.run_query(self.conn, "fixture repo claim", limit=5)
        sources = {row["source_rel"] for row in report["evidence"]}
        self.assertIn("docs/TEST.md", sources)
        self.assertIn("verification.tests", {claim["claim_key"] for claim in report["claims"]})

    def test_validation_record_and_contradiction_edge(self) -> None:
        claim = self.conn.execute(
            "SELECT * FROM claims WHERE claim_key = 'verification.tests' LIMIT 1"
        ).fetchone()
        added = knowledge.record_validation(
            self.conn,
            claim=claim,
            probe="fixture",
            status="mismatch",
            expected="1234",
            observed="1000",
            delta="-234",
            source_kind="test",
            detail="fixture mismatch",
            run_id="fixture-run",
        )
        self.assertTrue(added)
        knowledge.rebuild_graph(self.conn, self.repo)
        session = self.conn.execute(
            "SELECT * FROM entities WHERE key = 'session:validation:fixture-run'"
        ).fetchone()
        self.assertIsNotNone(session)
        edge = self.conn.execute(
            "SELECT COUNT(*) FROM relations WHERE src_id = ? AND rel = 'contradicts'",
            (session["id"],),
        ).fetchone()[0]
        self.assertEqual(edge, 1)

    def test_source_checks_read_real_files(self) -> None:
        lines = source_checks.evaluate(self.repo, "src/fixture.py", "lines")
        self.assertEqual(lines.status, "ok")
        self.assertEqual(lines.observed, len(FIXTURE_MODULE.splitlines()))
        occurrences = source_checks.evaluate(
            self.repo, "src/fixture.py", "occurrences:def test_"
        )
        self.assertEqual(occurrences.observed, 2)
        entries = source_checks.evaluate(self.repo, "data.json", "json-entries")
        self.assertEqual(entries.observed, 2)
        value = source_checks.evaluate(self.repo, "data.json", "json-value:value.count")
        self.assertEqual(value.observed, 7)
        missing = source_checks.evaluate(self.repo, "src/absent.py", "exists")
        self.assertEqual(missing.status, "missing")
        escape = source_checks.evaluate(self.repo, "../outside.txt", "exists")
        self.assertEqual(escape.status, "missing")
        absolute_ref = "C:" + "/Windows/win.ini"
        absolute = source_checks.evaluate(self.repo, absolute_ref, "exists")
        self.assertEqual(absolute.status, "missing")
        claim = {"number": 2, "object_text": "2"}
        self.assertEqual(
            knowledge.compare_claim(claim, source_checks.CheckResult("ok", 2))[0], "match"
        )
        self.assertEqual(
            knowledge.compare_claim(claim, source_checks.CheckResult("ok", 3))[0], "mismatch"
        )
        self.assertEqual(
            knowledge.compare_claim(claim, source_checks.CheckResult("missing"))[0], "mismatch"
        )
        evidence = self.conn.execute(
            "SELECT * FROM evidence WHERE kind = 'repo_doc' LIMIT 1"
        ).fetchone()
        knowledge.insert_claim(
            self.conn,
            evidence,
            {
                "claim_key": "gate.fixture",
                "subject": "gate fixture",
                "predicate": "count",
                "object_text": "99",
                "number": 99,
                "unit": "tests",
                "confidence": "proven",
                "source_line": 1,
                "quote": "gate fixture",
                "extractor": "test",
                "source_ref": "src/fixture.py",
                "check_spec": "occurrences:def test_",
            },
        )
        report = knowledge.validate(self.conn, self.repo)
        self.assertEqual(report["gate"], "FAIL")
        self.assertEqual(report["counts"]["mismatch"], 1)

    def test_slice_helper_is_single_claim_and_guarded(self) -> None:
        slices = self.root / "slices"
        with mock.patch.object(knowledge, "SLICE_DIR", slices), mock.patch.object(
            knowledge, "REPO_ROOT", self.repo
        ):
            first = knowledge.write_slice(self.slice_args())
            self.assertEqual(first["action"], "wrote")
            second = knowledge.write_slice(self.slice_args())
            self.assertEqual(second["action"], "unchanged")
            with self.assertRaises(SystemExit):
                knowledge.write_slice(self.slice_args(summary="Changed summary."))
            forced = knowledge.write_slice(self.slice_args(summary="Changed summary.", force=True))
            self.assertEqual(forced["action"], "overwrote")
            with self.assertRaises(SystemExit):
                knowledge.write_slice(self.slice_args(claim=[]))
            with self.assertRaises(SystemExit):
                knowledge.write_slice(self.slice_args(claim=["a|b|c|1|d|e|src/fixture.py|exists"] * 2))
            with self.assertRaises(SystemExit):
                knowledge.write_slice(self.slice_args(summary="Bad \u2014 dash."))
            url_summary = "See " + "https" + "://example.test."
            with self.assertRaises(SystemExit):
                knowledge.write_slice(self.slice_args(summary=url_summary))
            with self.assertRaises(SystemExit):
                knowledge.write_slice(
                    self.slice_args(claim=["a.b|A b|count|1|x|proven|src/absent.py|exists"])
                )
            with self.assertRaises(SystemExit):
                knowledge.write_slice(
                    self.slice_args(claim=["a.b|A b|count|3|x|proven|src/fixture.py|occurrences:def test_"])
                )

    def test_embedding_gap_is_explicit(self) -> None:
        report = knowledge.embedding_status()
        self.assertIn("available", report)
        self.assertIn("checks", report)
        self.assertTrue(report["gap"])
        for item in report["checks"]:
            self.assertIn("check", item)
            self.assertIn("present", item)


if __name__ == "__main__":
    unittest.main()
