"""Regression tests mutate disposable repository copies, never the source tree."""
import csv
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from validate_docs import ROOT, SCHEMAS, validate

MATRIX, TESTS, BACKLOG, RISKS = SCHEMAS


class DocumentationValidationTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="torutgen-doc-test-")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name) / "repository"
        shutil.copytree(ROOT, self.root, ignore=shutil.ignore_patterns(".git", "__pycache__", "target", "local", "builds", ".building-*"))

    def csv_rows(self, relative):
        with (self.root / relative).open(encoding="utf-8-sig", newline="") as stream:
            return list(csv.DictReader(stream))

    def write_rows(self, relative, rows):
        with (self.root / relative).open("w", encoding="utf-8", newline="") as stream:
            writer = csv.DictWriter(stream, fieldnames=SCHEMAS[relative], lineterminator="\n")
            writer.writeheader()
            writer.writerows(rows)

    def change(self, relative, **fields):
        rows = self.csv_rows(relative)
        rows[0].update(fields)
        self.write_rows(relative, rows)

    def fails(self, message):
        errors = validate(self.root).errors
        self.assertTrue(any(message in error for error in errors), errors)

    def test_baseline_passes(self):
        result = validate(self.root)
        self.assertEqual(result.errors, [])
        self.assertEqual(result.counts["requirements"], result.counts["tests"])

    def test_untracked_prd_requirement(self):
        with (self.root / "docs/01-product/PRD.md").open("a", encoding="utf-8") as stream:
            stream.write("\n| **PRD-ENG-999** | New requirement | P0 | M1 | New acceptance |\n")
        self.fails("PRD/matrix ID mismatch")

    def test_untracked_plain_text_prd_requirement(self):
        with (self.root / "docs/01-product/PRD.md").open("a", encoding="utf-8") as stream:
            stream.write("\n| PRD-ENG-999 | New requirement | P0 | M1 | New acceptance |\n")
        self.fails("PRD/matrix ID mismatch")

    def test_incidental_reference_cannot_replace_definition(self):
        path = self.root / "docs/01-product/PRD.md"
        lines = path.read_text(encoding="utf-8-sig").splitlines()
        path.write_text("\n".join(line for line in lines if not line.startswith("| **PRD-ENG-001**")) + "\nReference: PRD-ENG-001\n", encoding="utf-8")
        self.fails("PRD/matrix ID mismatch")

    def test_duplicate_prd_definition(self):
        path = self.root / "docs/01-product/PRD.md"
        row = next(line for line in path.read_text(encoding="utf-8-sig").splitlines() if line.startswith("| **PRD-ENG-001**"))
        with path.open("a", encoding="utf-8") as stream:
            stream.write("\n" + row + "\n")
        self.fails("Duplicate PRD requirement ID")

    def test_matrix_fields_match_prd(self):
        original = self.csv_rows(MATRIX)
        for key, value in {"priority": "P2", "milestone": "M8", "requirement": "Changed meaning", "acceptance": "Weaker acceptance"}.items():
            with self.subTest(field=key):
                rows = [dict(row) for row in original]
                rows[0][key] = value
                self.write_rows(MATRIX, rows)
                self.fails(f"PRD/matrix PRD-ENG-001: {key} mismatch")

    def test_nonexistent_matrix_test_link(self):
        self.change(MATRIX, test_id="TC-ENG-999")
        self.fails("Broken requirement/test link")

    def test_swapped_test_links(self):
        rows = self.csv_rows(TESTS)
        rows[0]["test_id"], rows[1]["test_id"] = rows[1]["test_id"], rows[0]["test_id"]
        self.write_rows(TESTS, rows)
        self.fails("Broken requirement/test link")

    def test_test_metadata_matches_matrix(self):
        original = self.csv_rows(TESTS)
        for key, value in {"priority": "P2", "milestone": "M8"}.items():
            with self.subTest(field=key):
                rows = [dict(row) for row in original]
                rows[0][key] = value
                self.write_rows(TESTS, rows)
                self.fails(f"Test/matrix PRD-ENG-001: {key} mismatch")

    def test_duplicate_ids(self):
        for relative, key, label in [(MATRIX, "id", "requirement ID"), (TESTS, "test_id", "test ID"), (BACKLOG, "issue_key", "backlog issue key"), (RISKS, "risk_id", "risk ID")]:
            with self.subTest(file=relative):
                rows = self.csv_rows(relative)
                original = rows[1][key]
                rows[1][key] = rows[0][key]
                self.write_rows(relative, rows)
                self.fails(f"Duplicate {label}")
                rows[1][key] = original
                self.write_rows(relative, rows)

    def test_duplicate_test_coverage(self):
        rows = self.csv_rows(TESTS)
        rows[1]["prd_id"] = rows[0]["prd_id"]
        self.write_rows(TESTS, rows)
        self.fails("Duplicate test requirement reference")

    def test_backlog_metadata_matches_matrix(self):
        original = self.csv_rows(BACKLOG)
        for key, value in {"priority": "P2", "milestone": "M8", "test_id": "TC-OPS-999", "owner_role": "Another role"}.items():
            with self.subTest(field=key):
                rows = [dict(row) for row in original]
                rows[0][key] = value
                self.write_rows(BACKLOG, rows)
                self.fails(f"Backlog/matrix {rows[0]['issue_key']}: {key} mismatch")

    def test_unknown_backlog_requirement(self):
        self.change(BACKLOG, prd_id="PRD-OPS-999")
        self.fails("Unknown backlog requirement")

    def test_operations_require_manual_gate(self):
        rows = self.csv_rows(BACKLOG)
        next(row for row in rows if row["prd_id"] == "OPS-INIT")["test_id"] = "TC-ENG-001"
        self.write_rows(BACKLOG, rows)
        self.fails("Invalid operations test link")

    def test_dependency_target_must_exist(self):
        self.change(BACKLOG, depends_on="OPS-INIT-999")
        self.fails("Unknown dependency")

    def test_dependency_cycle(self):
        rows = self.csv_rows(BACKLOG)
        rows[0]["depends_on"], rows[1]["depends_on"] = rows[1]["issue_key"], rows[0]["issue_key"]
        self.write_rows(BACKLOG, rows)
        self.fails("Backlog dependency cycle")

    def test_dependency_cannot_point_to_later_milestone(self):
        rows = self.csv_rows(BACKLOG)
        rows[0]["depends_on"] = next(row["issue_key"] for row in rows if row["milestone"] == "M8")
        self.write_rows(BACKLOG, rows)
        self.fails("Dependency is in a later milestone")

    def test_task_cannot_require_its_own_gate(self):
        self.change(BACKLOG, depends_on="gate:M0")
        self.fails("Dependency gate must precede task milestone")

    def test_ready_task_requires_estimate(self):
        self.change(BACKLOG, status="Ready", estimate="TBD")
        self.fails("Ready task lacks estimate")

    def test_missing_column_is_diagnostic(self):
        path = self.root / MATRIX
        path.write_text(path.read_text(encoding="utf-8-sig").replace("test_id,", "wrong_column,", 1), encoding="utf-8")
        self.fails("Invalid CSV headers")

    def test_duplicate_header_is_diagnostic(self):
        path = self.root / MATRIX
        path.write_text(path.read_text(encoding="utf-8-sig").replace("test_id,", "id,", 1), encoding="utf-8")
        self.fails("Invalid CSV headers")

    def test_wrong_csv_row_width(self):
        with (self.root / MATRIX).open("a", encoding="utf-8") as stream:
            stream.write("too,few,columns\n")
        self.fails("Invalid CSV row width")

    def test_malformed_csv_is_diagnostic(self):
        with (self.root / MATRIX).open("a", encoding="utf-8") as stream:
            stream.write('"unterminated\n')
        self.fails("Cannot read CSV")

    def test_missing_required_file_is_diagnostic(self):
        (self.root / TESTS).unlink()
        self.fails("Missing/empty")

    def test_invalid_utf8_is_diagnostic(self):
        (self.root / "invalid.md").write_bytes(b"\xff")
        self.fails("Cannot read UTF-8 file")

    def test_blank_required_field(self):
        self.change(TESTS, expected=" ")
        self.fails("Missing expected")

    def test_invalid_risk_scores(self):
        for fields, message in [({"impact_1_5": "6", "risk_score": "30"}, "outside 1..5"), ({"risk_score": "0"}, "Bad score"), ({"risk_score": "bad"}, "Malformed risk score")]:
            with self.subTest(fields=fields):
                self.change(RISKS, **fields)
                self.fails(message)

    def test_engine_test_success_cannot_be_fabricated(self):
        self.change(TESTS, last_result="Passed")
        self.fails("Test result requires implemented code and local evidence")

    def test_implemented_test_still_requires_evidence(self):
        self.change(TESTS, implementation="Implemented", last_result="Passed", evidence="TBD")
        self.fails("Test result requires implemented code and local evidence")

    def test_evidence_cannot_escape_repository(self):
        self.change(TESTS, implementation="Implemented", last_result="Passed", evidence="../PACKAGE_MANIFEST.json")
        self.fails("Test result requires implemented code and local evidence")

    def test_implemented_test_with_local_evidence_is_allowed(self):
        self.change(TESTS, implementation="Implemented", last_result="Passed", evidence="docs/02-engineering/M1_RUN_REPORT.md")
        self.assertEqual(validate(self.root).errors, [])

    def test_broken_markdown_link(self):
        (self.root / "broken.md").write_text("[missing](no-such-file.md)\n", encoding="utf-8")
        self.fails("Broken/outside local link")

    def test_semver_and_build_metadata(self):
        path = self.root / "VERSION"
        for value in ["01.0.0", "0.01.0", "0.0.01", "0.0.0-01"]:
            with self.subTest(value=value):
                path.write_text(value, encoding="utf-8")
                self.fails("Engine SemVer format invalid")
        path.write_text("0.1.0-alpha.1+local.42", encoding="utf-8")
        self.assertEqual(validate(self.root).errors, [])

    def test_cli_failure_has_nonzero_exit_and_no_traceback(self):
        (self.root / "VERSION").unlink()
        completed = subprocess.run([sys.executable, str(ROOT / "quality/validate_docs.py"), "--root", str(self.root)], capture_output=True, text=True, encoding="utf-8")
        self.assertEqual(completed.returncode, 1)
        self.assertIn("Documentation validation FAILED", completed.stdout)
        self.assertNotIn("Traceback", completed.stderr)

    def test_consistently_added_requirement_is_allowed(self):
        identifier, test_id = "PRD-ENG-999", "TC-ENG-999"
        rows = self.csv_rows(MATRIX)
        new_row = dict(rows[0], id=identifier, test_id=test_id, requirement="New requirement", acceptance="New acceptance")
        rows.append(new_row)
        self.write_rows(MATRIX, rows)
        with (self.root / "docs/01-product/PRD.md").open("a", encoding="utf-8") as stream:
            stream.write(f"\n| **{identifier}** | New requirement | P0 | M1 | New acceptance |\n")
        rows = self.csv_rows(TESTS)
        rows.append(dict(rows[0], test_id=test_id, prd_id=identifier, scenario="New requirement", expected="New acceptance"))
        self.write_rows(TESTS, rows)
        rows = self.csv_rows(BACKLOG)
        template = next(row for row in rows if row["prd_id"] == "PRD-ENG-001")
        rows.append(dict(template, issue_key="BL-PRD-ENG-999", prd_id=identifier, test_id=test_id, title="New requirement", acceptance="New acceptance"))
        self.write_rows(BACKLOG, rows)
        self.assertEqual(validate(self.root).errors, [])


if __name__ == "__main__":
    unittest.main()
