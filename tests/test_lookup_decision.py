import contextlib
import io
import tempfile
import unittest
from pathlib import Path

from lookup_decision import main


def run_lookup(root, *args):
    stdout, stderr = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(stdout), contextlib.redirect_stderr(stderr):
        try:
            status = main(["--root", str(root), *args])
        except SystemExit as exit_result:
            status = exit_result.code
    return status, stdout.getvalue(), stderr.getvalue()


class SyntheticLedgerTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        (self.root / "docs").mkdir()
        (self.root / "kit").mkdir()
        self.ledger = self.root / "docs/decisions.md"
        self.digest = self.root / "docs/decisions-current.md"
        self.ledger.write_text(
            "- **D-022** Earlier file position for REQ-001.\n"
            "- **D-004** Reviewed source.\n"
            "**D-005** Another source.\n"
            "- **D-013** Has the text on the next line.\n"
            "Continuation with reQ-001 [a-z]+.\n"
            "- **D-021** Final REQ-001.\n",
            encoding="utf-8",
        )
        self.digest.write_text(
            "# Digest\nThrough D-005.\n\n## Money\n"
            "- D-0004 (money) Functional REQ-001, mentioning D-013.\n"
            "\n## Task-scoped\n- T123: D-005\n",
            encoding="utf-8",
        )
        (self.root / "kit/tasks.json").write_text('{"tasks":[{"id":"T123"}]}', encoding="utf-8")
        (self.root / "kit/superseded_decisions.json").write_text(
            '{"superseded":{"D-004":"D-022"}}', encoding="utf-8",
        )

    def test_numeric_pending_order_continuation_and_literal_metacharacters(self):
        status, summary, _ = run_lookup(self.root, "--term", "req-001", "--limit", "1")
        self.assertEqual(status, 0)
        self.assertIn("Pending ledger entries (3)", summary)
        self.assertIn("D-022 ", summary)
        self.assertIn("… 2 more matches omitted", summary)
        self.assertIn("D-004 -> D-022 (superseded, replacement above watermark)", summary)
        status, summary, _ = run_lookup(self.root, "--term", "[a-z]+")
        self.assertEqual(status, 0)
        self.assertIn("Pending ledger entries (1)", summary)
        self.assertIn("D-013 ", summary)
        self.assertIn("match on line 5", summary)

    def test_exact_number_ignores_digest_prose_mentions(self):
        status, summary, _ = run_lookup(self.root, "--id", "D-0013")
        self.assertEqual(status, 0)
        self.assertIn("Reviewed digest rows (0)", summary)
        self.assertIn("Pending ledger entry D-013", summary)

    def test_section_heading_and_intro_do_not_belong_to_previous_entry(self):
        with self.ledger.open("a", encoding="utf-8") as source:
            source.write("\n## New section needle\nIntroduction with needle.\n- **D-030** Next entry.\n")
        status, summary, _ = run_lookup(self.root, "--term", "needle")
        self.assertEqual(status, 1)
        self.assertIn("Pending ledger entries (0)", summary)
        status, full, _ = run_lookup(self.root, "--id", "D-021", "--full")
        self.assertEqual(status, 0)
        self.assertIn("**D-021** Final REQ-001.", full)
        self.assertNotIn("needle", full)
        self.assertNotIn("**D-030**", full)

    def test_mixed_digest_row_labels_selected_ids(self):
        self.digest.write_text(
            self.digest.read_text(encoding="utf-8").replace("D-0004 (money)", "D-0004, D-013 (money)"),
            encoding="utf-8",
        )
        status, summary, _ = run_lookup(self.root, "--term", "functional")
        self.assertEqual(status, 0)
        self.assertIn("[reviewed IDs: D-004]", summary)
        self.assertIn("[pending IDs: D-013]", summary)
        status, summary, _ = run_lookup(self.root, "--id", "D-013")
        self.assertEqual(status, 0)
        self.assertNotIn("[reviewed IDs:", summary)
        self.assertIn("[pending IDs: D-013]", summary)

    def test_replacement_missing_from_ledger_is_labeled(self):
        (self.root / "kit/superseded_decisions.json").write_text(
            '{"superseded":{"D-004":"D-999"},"partial":{"D-004":{"by":"D-002"}}}',
            encoding="utf-8",
        )
        status, summary, _ = run_lookup(self.root, "--id", "D-004")
        self.assertEqual(status, 0)
        self.assertIn("D-004 -> D-999 (superseded, replacement absent from ledger)", summary)
        self.assertIn("D-004 -> D-002 (partial replacement, replacement absent from ledger)", summary)

    def test_multiline_term_is_rejected_and_diagnostics_are_bounded(self):
        for term in ("first\nsecond", "first\rsecond"):
            with self.subTest(term=term):
                status, stdout, error = run_lookup(self.root, "--term", term)
                self.assertEqual(status, 2)
                self.assertEqual(stdout, "")
                self.assertIn("--term must be a single line", error)
        status, stdout, error = run_lookup(self.root, "--id", "bad" * 1500)
        self.assertEqual(status, 2)
        self.assertEqual(stdout, "")
        self.assertLess(len(error), 800)
        self.assertTrue(error.endswith("…\n"))

    def test_duplicate_numeric_ledger_id_is_reported(self):
        with self.ledger.open("a", encoding="utf-8") as source:
            source.write("- **D-0004** Duplicate with different padding.\n")
        status, stdout, error = run_lookup(self.root, "--id", "D-004")
        self.assertEqual(status, 2)
        self.assertEqual(stdout, "")
        self.assertIn("duplicate ledger ID occurrence(s): D-004", error)

    def test_missing_and_malformed_watermark(self):
        for header in ("", "Through D-005x\n", "Through D-005.\nThrough D-006.\n"):
            with self.subTest(header=header):
                self.digest.write_text(header, encoding="utf-8")
                status, stdout, error = run_lookup(self.root, "--term", "REQ-001")
                self.assertEqual(status, 2)
                self.assertEqual(stdout, "")
                self.assertIn("expected one valid", error)

    def test_late_merge_at_or_below_bound_reports_invalid_digest(self):
        with self.ledger.open("a", encoding="utf-8") as source:
            source.write("- **D-003** Late merge\n")
        status, stdout, error = run_lookup(self.root, "--id", "D-003")
        self.assertEqual(status, 2)
        self.assertEqual(stdout, "")
        self.assertIn("D-003 is at or below the bound but not in the digest", error)

    def test_missing_input_is_not_a_miss(self):
        self.ledger.unlink()
        status, stdout, error = run_lookup(self.root, "--term", "REQ-001")
        self.assertEqual(status, 2)
        self.assertEqual(stdout, "")
        self.assertIn("decisions.md", error)

    def test_miss_scope_and_full_entry_restriction(self):
        status, summary, _ = run_lookup(self.root, "--term", "different wording")
        self.assertEqual(status, 1)
        self.assertIn("Pending ledger entries (0)", summary)
        self.assertIn("A miss can overlook different wording", summary)
        status, _, error = run_lookup(self.root, "--term", "REQ-001", "--full")
        self.assertEqual(status, 2)
        self.assertIn("--full requires --id", error)


if __name__ == "__main__":
    unittest.main()
