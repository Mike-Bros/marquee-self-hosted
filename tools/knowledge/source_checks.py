"""Read-only source checks for the knowledge layer.

Each check re-reads one repository file and derives a value from its bytes.
The checks never write to the source file, never follow a network path and
never invent a value: a missing or unreadable file is reported as missing or
error rather than guessed.
"""

from __future__ import annotations

import json
from dataclasses import dataclass, field
from pathlib import Path


CHECK_KINDS = ("exists", "lines", "occurrences", "json-entries", "json-value")


@dataclass
class CheckResult:
    status: str
    observed: object = None
    sources: list[str] = field(default_factory=list)
    detail: str = ""

    def as_dict(self) -> dict:
        return {
            "status": self.status,
            "observed": self.observed,
            "sources": self.sources,
            "detail": self.detail,
        }


def resolve_source(repo: Path, source_ref: str) -> Path | None:
    """Resolve a repository-relative source reference, refusing escapes."""
    if not source_ref or not source_ref.strip():
        return None
    reference = source_ref.strip().replace("\\", "/")
    path = Path(reference)
    if path.is_absolute() or path.drive or reference.startswith("//"):
        return None
    root = Path(repo).resolve()
    candidate = (root / path).resolve()
    try:
        candidate.relative_to(root)
    except ValueError:
        return None
    return candidate


def parse_check(check_spec: str) -> tuple[str, str]:
    kind, _, argument = (check_spec or "").partition(":")
    return kind.strip(), argument


def evaluate(repo: Path, source_ref: str, check_spec: str) -> CheckResult:
    """Re-read one source file and derive the checked value.

    source_ref must be a repository-relative path. check_spec is one of
    exists, lines, occurrences:<literal>, json-entries or json-value:<path>.
    """
    path = resolve_source(repo, source_ref)
    if path is None:
        return CheckResult(
            "missing",
            detail="source must be a repository-relative path",
        )
    if not path.is_file():
        return CheckResult("missing", detail="source file not found", sources=[source_ref])
    kind, argument = parse_check(check_spec)
    if kind not in CHECK_KINDS:
        return CheckResult(
            "error",
            detail="unknown check kind: " + (kind or "(empty)"),
            sources=[source_ref],
        )
    try:
        data = path.read_bytes()
    except OSError as error:
        return CheckResult("error", detail="read failed: " + str(error), sources=[source_ref])
    text = data.decode("utf-8", errors="replace")
    if kind == "exists":
        return CheckResult("ok", 1, [source_ref], "file exists")
    if kind == "lines":
        return CheckResult("ok", len(text.splitlines()), [source_ref], "line count")
    if kind == "occurrences":
        if argument == "":
            return CheckResult(
                "error", detail="occurrences needs a literal argument", sources=[source_ref]
            )
        return CheckResult(
            "ok", text.count(argument), [source_ref], "literal occurrences"
        )
    try:
        payload = json.loads(text)
    except ValueError as error:
        return CheckResult(
            "error", detail="json unreadable: " + str(error), sources=[source_ref]
        )
    if kind == "json-entries":
        if isinstance(payload, (list, dict)):
            return CheckResult(
                "ok", len(payload), [source_ref], "top-level JSON entries"
            )
        return CheckResult(
            "error", detail="json-entries needs an array or object", sources=[source_ref]
        )
    current = payload
    for part in argument.split("."):
        if part == "":
            continue
        if isinstance(current, list):
            try:
                current = current[int(part)]
            except (ValueError, IndexError):
                return CheckResult(
                    "error", detail="json path not found: " + argument, sources=[source_ref]
                )
        elif isinstance(current, dict):
            if part not in current:
                return CheckResult(
                    "error", detail="json path not found: " + argument, sources=[source_ref]
                )
            current = current[part]
        else:
            return CheckResult(
                "error", detail="json path not found: " + argument, sources=[source_ref]
            )
    if isinstance(current, bool):
        current = int(current)
    if isinstance(current, (int, float)):
        value = int(current) if float(current).is_integer() else current
        return CheckResult(
            "ok", value, [source_ref], "json value at " + argument
        )
    if isinstance(current, str):
        try:
            number = int(current.replace(",", ""))
        except ValueError:
            return CheckResult(
                "ok", current, [source_ref], "json string value at " + argument
            )
        return CheckResult(
            "ok", number, [source_ref], "json value at " + argument
        )
    return CheckResult(
        "error", detail="json value is not a number or string", sources=[source_ref]
    )
