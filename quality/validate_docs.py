#!/usr/bin/env python3
"""Validate the documentation baseline; no engine test results are implied."""
from __future__ import annotations

import argparse
import csv
import re
from collections import Counter
from dataclasses import dataclass, field
from pathlib import Path
from urllib.parse import unquote

ROOT = Path(__file__).resolve().parents[1]
REQ_ID = re.compile(r"PRD-[A-Z]{2,3}-\d{3}")
MILESTONE = re.compile(r"M[0-8]")
NUMBER = r"(?:0|[1-9]\d*)"
PRE_ID = rf"(?:{NUMBER}|[0-9A-Za-z-]*[A-Za-z-][0-9A-Za-z-]*)"
SEMVER = re.compile(rf"{NUMBER}\.{NUMBER}\.{NUMBER}(?:-{PRE_ID}(?:\.{PRE_ID})*)?(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?")
SCHEMAS = {
    "docs/01-product/TRACEABILITY_MATRIX.csv": "id group category requirement priority milestone acceptance test_id owner_role status evidence".split(),
    "docs/02-engineering/TEST_CASE_CATALOG.csv": "test_id prd_id test_type scenario expected milestone priority implementation last_result evidence".split(),
    "docs/03-delivery/BACKLOG.csv": "issue_key epic title prd_id priority milestone owner_role status estimate depends_on acceptance test_id".split(),
    "docs/03-delivery/RISK_REGISTER.csv": "risk_id risk likelihood_1_5 impact_1_5 risk_score owner_role trigger mitigation contingency status decision_record".split(),
}
REQUIRED = [
    "README.md", "VERSION", "DOCS_VERSION", "CHANGELOG.md", "NOTICE.md",
    "docs/01-product/PRD.md", "docs/02-engineering/ARCHITECTURE.md",
    "docs/02-engineering/AI_AGENT_PROTOCOL.md", "docs/02-engineering/SECURITY_AND_PRIVACY.md",
    "docs/03-delivery/ROADMAP.md", "docs/03-delivery/VERSIONING_AND_RELEASES.md",
    "docs/03-delivery/GITHUB_SETUP.md", "docs/05-governance/DECISIONS_AND_OPEN_QUESTIONS.md",
    "docs/05-governance/REVIEW_FIXES.md", ".github/CODEOWNERS",
    ".github/PULL_REQUEST_TEMPLATE.md", ".github/workflows/docs-quality.yml",
    ".github/ISSUE_TEMPLATE/bug_report.yml", ".github/ISSUE_TEMPLATE/feature_request.yml",
    "quality/test_validate_docs.py", *SCHEMAS,
]


@dataclass
class ValidationResult:
    errors: list[str] = field(default_factory=list)
    counts: dict[str, int] = field(default_factory=dict)

    def check(self, ok: bool, message: str) -> None:
        if not ok:
            self.errors.append(message)


def validate(root: Path = ROOT) -> ValidationResult:
    root = root.resolve()
    result = ValidationResult()
    check = result.check

    def read(relative: str) -> str:
        try:
            return (root / relative).read_text(encoding="utf-8-sig")
        except (OSError, UnicodeError) as exc:
            result.errors.append(f"Cannot read UTF-8 file {relative}: {exc}")
            return ""

    for relative in REQUIRED:
        path = root / relative
        check(path.is_file() and path.stat().st_size > 0, f"Missing/empty: {relative}")

    def read_csv(relative: str) -> list[dict[str, str]]:
        rows = []
        try:
            with (root / relative).open(encoding="utf-8-sig", newline="") as stream:
                reader = csv.DictReader(stream, strict=True)
                headers = reader.fieldnames or []
                if len(headers) != len(set(headers)) or set(headers) != set(SCHEMAS[relative]):
                    result.errors.append(f"Invalid CSV headers: {relative}")
                    return []
                for row in reader:
                    if None in row or any(value is None for value in row.values()):
                        result.errors.append(f"Invalid CSV row width: {relative}:{reader.line_num}")
                        continue
                    for key, value in row.items():
                        check(bool(value.strip()), f"Missing {key}: {relative}:{reader.line_num}")
                    rows.append(row)
        except (OSError, UnicodeError, csv.Error) as exc:
            result.errors.append(f"Cannot read CSV {relative}: {exc}")
        return rows

    def index(rows: list[dict[str, str]], key: str, label: str) -> dict[str, dict[str, str]]:
        for value, count in Counter(row[key] for row in rows).items():
            check(count == 1, f"Duplicate {label}: {value}")
        return {row[key]: row for row in rows}

    def compare(row: dict[str, str], reference: dict[str, str], fields: tuple[str, ...], label: str) -> None:
        for key in fields:
            check(row[key] == reference[key], f"{label}: {key} mismatch ({row[key]!r} != {reference[key]!r})")

    version = read("VERSION").strip()
    docs_version = read("DOCS_VERSION").strip()
    check(SEMVER.fullmatch(version) is not None, "Engine SemVer format invalid")
    check(re.fullmatch(rf"{NUMBER}\.{NUMBER}\.{NUMBER}", docs_version) is not None, "Document SemVer invalid")
    check(f"[docs/{docs_version}]" in read("CHANGELOG.md"), "Docs version not found in CHANGELOG")

    # Definitions are table rows; incidental references cannot substitute for them.
    prd_rows = []
    for line_number, line in enumerate(read("docs/01-product/PRD.md").splitlines(), 1):
        if not re.match(r"^\s*\|\s*(?:\*\*)?PRD-", line):
            continue
        cells = [cell.strip() for cell in re.split(r"(?<!\\)\|", line.strip())[1:-1]]
        if len(cells) != 5:
            result.errors.append(f"Invalid PRD requirement row: line {line_number}")
            continue
        identifier = cells[0].removeprefix("**").removesuffix("**")
        check(REQ_ID.fullmatch(identifier) is not None, f"Malformed PRD id: {identifier}")
        row = dict(zip(("id", "requirement", "priority", "milestone", "acceptance"), cells))
        row["id"] = identifier
        prd_rows.append(row)
    prd = index(prd_rows, "id", "PRD requirement ID")
    check(bool(prd), "No PRD requirement definitions found")

    requirements = read_csv("docs/01-product/TRACEABILITY_MATRIX.csv")
    matrix = index(requirements, "id", "requirement ID")
    index(requirements, "test_id", "matrix test ID")
    check(set(prd) == set(matrix), f"PRD/matrix ID mismatch: untracked={sorted(set(prd) - set(matrix))}; undefined={sorted(set(matrix) - set(prd))}")
    for identifier, row in matrix.items():
        check(REQ_ID.fullmatch(identifier) is not None, f"Malformed req id: {identifier}")
        check(row["priority"] in {"P0", "P1", "P2"}, f"Unknown priority: {identifier}")
        check(MILESTONE.fullmatch(row["milestone"]) is not None, f"Unknown milestone: {identifier}")
        check(re.fullmatch(r"TC-[A-Z]{2,3}-\d{3}", row["test_id"]) is not None, f"Malformed matrix test ID: {identifier}")
        if identifier in prd:
            compare(row, prd[identifier], ("requirement", "acceptance", "priority", "milestone"), f"PRD/matrix {identifier}")

    tests = read_csv("docs/02-engineering/TEST_CASE_CATALOG.csv")
    test_index = index(tests, "test_id", "test ID")
    index(tests, "prd_id", "test requirement reference")
    check({row["prd_id"] for row in tests} == set(matrix), "Test coverage references mismatched")
    check(len(tests) == len(requirements), "Test catalog count doesn't match PRD requirements")
    for row in tests:
        identifier = row["prd_id"]
        if identifier in matrix:
            compare(row, matrix[identifier], ("test_id", "priority", "milestone"), f"Test/matrix {identifier}")
        check(row["implementation"] in {"Not implemented", "Partial", "Implemented"}, f"Unknown test implementation: {row['test_id']}")
        check(row["last_result"] in {"Not run", "Passed", "Failed", "Blocked"}, f"Unknown test result: {row['test_id']}")
        if row["last_result"] in {"Passed", "Failed"}:
            evidence = (root / row["evidence"]).resolve()
            check(row["implementation"] == "Implemented" and evidence.is_relative_to(root) and evidence.is_file(), f"Test result requires implemented code and local evidence: {row['test_id']}")
    for identifier, row in matrix.items():
        check(row["test_id"] in test_index and test_index[row["test_id"]]["prd_id"] == identifier, f"Broken requirement/test link: {identifier} -> {row['test_id']}")

    backlog = read_csv("docs/03-delivery/BACKLOG.csv")
    tasks = index(backlog, "issue_key", "backlog issue key")
    check({row["prd_id"] for row in backlog if row["prd_id"] != "OPS-INIT"} == set(matrix), "Backlog/PRD mismatch")
    dependencies: dict[str, list[str]] = {}
    for row in backlog:
        key, identifier = row["issue_key"], row["prd_id"]
        check(row["priority"] in {"P0", "P1", "P2"}, f"Unknown backlog priority: {key}")
        check(MILESTONE.fullmatch(row["milestone"]) is not None, f"Unknown backlog milestone: {key}")
        if identifier in matrix:
            compare(row, matrix[identifier], ("test_id", "priority", "milestone", "owner_role"), f"Backlog/matrix {key}")
        elif identifier == "OPS-INIT":
            check(row["test_id"] == "Manual-Gate", f"Invalid operations test link: {key}")
        else:
            result.errors.append(f"Unknown backlog requirement: {key} -> {identifier}")
        dependencies[key] = [] if row["depends_on"] == "None" else [dep.strip() for dep in row["depends_on"].split(";")]
        for dep in dependencies[key]:
            if re.fullmatch(r"gate:M[0-8]", dep):
                check(MILESTONE.fullmatch(row["milestone"]) is not None and dep[-1] < row["milestone"][-1], f"Dependency gate must precede task milestone: {key} -> {dep}")
            elif dep not in tasks:
                result.errors.append(f"Unknown dependency: {key} -> {dep}")
            else:
                check(tasks[dep]["milestone"] <= row["milestone"], f"Dependency is in a later milestone: {key} -> {dep}")
        if row["status"] in {"Ready", "In Progress", "In Review", "Verified", "Done"}:
            check(row["estimate"] not in {"TBD", "Not estimated"}, f"Ready task lacks estimate: {key}")

    visiting: set[str] = set()
    visited: set[str] = set()

    def visit(key: str) -> None:
        if key in visiting:
            result.errors.append(f"Backlog dependency cycle: {key}")
            return
        if key in visited:
            return
        visiting.add(key)
        for dep in dependencies.get(key, []):
            if dep in tasks:
                visit(dep)
        visiting.remove(key)
        visited.add(key)

    for key in tasks:
        visit(key)

    risks = read_csv("docs/03-delivery/RISK_REGISTER.csv")
    index(risks, "risk_id", "risk ID")
    check(bool(risks), "Risk register is empty")
    for row in risks:
        try:
            likelihood, impact, score = (int(row[key]) for key in ("likelihood_1_5", "impact_1_5", "risk_score"))
            check(1 <= likelihood <= 5 and 1 <= impact <= 5, f"Risk inputs outside 1..5: {row['risk_id']}")
            check(score == likelihood * impact, f"Bad score: {row['risk_id']}")
        except ValueError:
            result.errors.append(f"Malformed risk score: {row['risk_id']}")

    for path in sorted(root.rglob("*")):
        if any(part in {".git", "__pycache__", "target", "local"} for part in path.relative_to(root).parts):
            continue
        if not path.is_file() or path.suffix.lower() not in {".md", ".yml", ".yaml", ".csv", ".txt", ".py"}:
            continue
        text = read(path.relative_to(root).as_posix())
        if path.suffix.lower() != ".md":
            continue
        for target in re.findall(r"\]\(([^)]+)\)", text):
            target = target.split("#", 1)[0]
            if not target or re.match(r"^[a-z][a-z0-9+.-]*:", target, flags=re.I):
                continue
            destination = (path.parent / unquote(target)).resolve()
            check(destination.is_relative_to(root) and destination.exists(), f"Broken/outside local link {path.relative_to(root)} -> {target}")

    result.counts = dict(requirements=len(requirements), tests=len(tests), tasks=len(backlog), risks=len(risks))
    return result


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=ROOT, help="Repository root (defaults to this script's repository)")
    result = validate(parser.parse_args().root)
    if result.errors:
        print("Documentation validation FAILED:")
        for error in result.errors:
            print(" -", error)
        return 1
    counts = result.counts
    print(f"Documentation validation OK: {counts['requirements']} requirements, {counts['tests']} planned tests, {counts['tasks']} tasks, {counts['risks']} risks.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
