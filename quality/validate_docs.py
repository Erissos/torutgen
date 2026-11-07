#!/usr/bin/env python3
"""TÖRÜTGEN documentation consistency checks (not engine code)."""
from __future__ import annotations
import csv
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
errors: list[str] = []

def check(ok: bool, message: str) -> None:
    if not ok:
        errors.append(message)

def read_csv(relative: str) -> list[dict[str, str]]:
    with (ROOT / relative).open(encoding="utf-8-sig", newline="") as stream:
        return list(csv.DictReader(stream))

required = [
    "README.md", "VERSION", "DOCS_VERSION", "CHANGELOG.md", "NOTICE.md",
    "docs/01-product/PRD.md", "docs/01-product/TRACEABILITY_MATRIX.csv",
    "docs/02-engineering/ARCHITECTURE.md", "docs/02-engineering/AI_AGENT_PROTOCOL.md",
    "docs/02-engineering/SECURITY_AND_PRIVACY.md", "docs/02-engineering/TEST_CASE_CATALOG.csv",
    "docs/03-delivery/ROADMAP.md", "docs/03-delivery/BACKLOG.csv",
    "docs/03-delivery/RISK_REGISTER.csv", "docs/03-delivery/VERSIONING_AND_RELEASES.md",
    "docs/03-delivery/GITHUB_SETUP.md", "docs/05-governance/DECISIONS_AND_OPEN_QUESTIONS.md",
    ".github/CODEOWNERS", ".github/PULL_REQUEST_TEMPLATE.md",
    ".github/ISSUE_TEMPLATE/bug_report.yml", ".github/ISSUE_TEMPLATE/feature_request.yml",
]
for file in required:
    p = ROOT / file
    check(p.is_file() and p.stat().st_size > 0, f"Missing/empty: {file}")

for file in ROOT.rglob("*"):
    if file.is_file() and file.suffix.lower() in {".md", ".yml", ".yaml", ".csv", ".txt"}:
        try:
            file.read_text(encoding="utf-8-sig")
        except UnicodeError:
            errors.append(f"Not UTF-8: {file.relative_to(ROOT)}")

vers = (ROOT / "VERSION").read_text(encoding="utf-8").strip()
docs_vers = (ROOT / "DOCS_VERSION").read_text(encoding="utf-8").strip()
check(bool(re.fullmatch(r"0|[1-9]\d*", vers.split(".")[0])), "Engine version invalid major")
check(bool(re.fullmatch(r"\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?", vers)), "Engine SemVer format invalid")
check(bool(re.fullmatch(r"\d+\.\d+\.\d+", docs_vers)), "Document SemVer invalid")
check(f"docs/{docs_vers}" in (ROOT / "CHANGELOG.md").read_text(encoding="utf-8"), "Docs version not found in CHANGELOG")

requirements = read_csv("docs/01-product/TRACEABILITY_MATRIX.csv")
ids = [r["id"] for r in requirements]
check(len(ids) == len(set(ids)), "Duplicate requirement IDs")
check(len(ids) >= 80, "Unexpectedly small requirement inventory")
prd = (ROOT / "docs/01-product/PRD.md").read_text(encoding="utf-8")
for r in requirements:
    check(bool(re.fullmatch(r"PRD-[A-Z]{2,3}-\d{3}", r["id"])), f"Malformed req id: {r['id']}")
    check(r["id"] in prd, f"Requirement not in PRD: {r['id']}")
    check(r["priority"] in {"P0", "P1", "P2"}, f"Unknown priority: {r['id']}")
    check(re.fullmatch(r"M[0-8]", r["milestone"]) is not None, f"Unknown milestone: {r['id']}")
    for col in ("requirement", "acceptance", "test_id", "owner_role", "status"):
        check(bool(r[col].strip()), f"Missing {col}: {r['id']}")

tests = read_csv("docs/02-engineering/TEST_CASE_CATALOG.csv")
check(len(tests) == len(requirements), "Test catalog count doesn't match PRD requirements")
check(set(t["prd_id"] for t in tests) == set(ids), "Test coverage references mismatched")
check(len({t["test_id"] for t in tests}) == len(tests), "Test IDs duplicated")
check(all(t["last_result"] == "Not run" for t in tests), "Documentation-only package must not assert test runs")

backlog = read_csv("docs/03-delivery/BACKLOG.csv")
check(set(ids) == {b["prd_id"] for b in backlog if b["prd_id"] != "OPS-INIT"}, "Backlog/PRD mismatch")
check(len(backlog) >= len(ids), "Missing backlog tasks")
risks = read_csv("docs/03-delivery/RISK_REGISTER.csv")
check(len(risks) >= 20, "Risk register not comprehensive")
check(len({r["risk_id"] for r in risks}) == len(risks), "Risk IDs duplicated")
for r in risks:
    try:
        check(int(r["risk_score"]) == int(r["impact_1_5"]) * int(r["likelihood_1_5"]), f"Bad score: {r['risk_id']}")
    except ValueError:
        errors.append(f"Malformed risk score: {r['risk_id']}")

# Resolve Markdown link targets internal to the repository.
link = re.compile(r"\]\(([^)]+)\)")
for file in ROOT.rglob("*.md"):
    content = file.read_text(encoding="utf-8")
    for target in link.findall(content):
        target = target.split("#", 1)[0]
        if not target or re.match(r"^[a-z][a-z0-9+.-]*:", target, flags=re.I):
            continue
        dest = (file.parent / target).resolve()
        check(dest.is_file() or dest.is_dir(), f"Broken link {file.relative_to(ROOT)} -> {target}")

if errors:
    print("Documentation validation FAILED:")
    for error in errors:
        print(" -", error)
    sys.exit(1)
print(f"Documentation validation OK: {len(requirements)} requirements, {len(tests)} planned tests, {len(backlog)} tasks, {len(risks)} risks.")
