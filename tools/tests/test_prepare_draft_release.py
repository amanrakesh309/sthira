"""Candidate selection must fail before contacting GitHub when setup is incomplete."""
import importlib.util
from pathlib import Path
import unittest

spec = importlib.util.spec_from_file_location(
    "prepare_draft_release", Path(__file__).parents[1] / "prepare-draft-release.py"
)
release = importlib.util.module_from_spec(spec)
spec.loader.exec_module(release)


class CandidateSelectionTest(unittest.TestCase):
    def test_requires_explicit_candidate_instead_of_reusing_old_assets(self):
        for env in [{}, {"STHIRA_CANDIDATE_SHA": "a" * 40}, {"STHIRA_CANDIDATE_RUN": "123"}]:
            with self.subTest(env=env), self.assertRaisesRegex(RuntimeError, "candidate"):
                release.candidate_selection(env)

    def test_accepts_only_an_exact_commit_and_numeric_run(self):
        self.assertEqual(
            release.candidate_selection({"STHIRA_CANDIDATE_SHA": "a" * 40, "STHIRA_CANDIDATE_RUN": "123"}),
            ("a" * 40, 123),
        )
        for sha, run in [("master", "123"), ("a" * 39, "123"), ("g" * 40, "123"), ("a" * 40, "-1"), ("a" * 40, "123;echo"), ("a" * 40, "0")]:
            with self.subTest(sha=sha, run=run), self.assertRaisesRegex(RuntimeError, "candidate"):
                release.candidate_selection({"STHIRA_CANDIDATE_SHA": sha, "STHIRA_CANDIDATE_RUN": run})


if __name__ == "__main__":
    unittest.main()
