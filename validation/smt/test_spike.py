"""Opt-in boundary checks for the SMT spike.

Run with PYTHONPATH=validation and python -m unittest smt.test_spike in
the experiment environment after building the pinned audit worker.
"""

import copy
import json
import subprocess
import unittest
from pathlib import Path
from unittest.mock import Mock

import validate_design as oracle
from jsonschema import Draft202012Validator, ValidationError

from .adapter import Batch, boolean_model, check
from .model import replay
from .observation import observe_batch
from .replay import Tools, expected, measure


class SearchControls(unittest.TestCase):
    """Check search failures and observation isolation with fixed inputs."""

    def setUp(self) -> None:
        """Load the reviewed request domain and reference IR per test."""
        self.domain = Draft202012Validator(
            json.loads(Path("contracts/request.schema.json").read_text())
        )
        self.rules = json.loads(Path("examples/tenant-write/policy.json").read_text())[
            "rules"
        ]

    def test_incomplete(self) -> None:
        """An unknown or interrupted engine provides no answer."""
        engine = Mock()
        engine.check.return_value = "unknown"
        self.assertEqual(check(engine, []), "unresolved")
        engine.check.side_effect = TimeoutError
        self.assertEqual(check(engine, []), "unresolved")

    def test_invalid_witness(self) -> None:
        """Reject a spurious grant violation, wrong arity and a non-Boolean."""
        with self.assertRaisesRegex(AssertionError, "spurious witness"):
            replay(["True"] * 5, self.rules, "tenant-isolation", self.domain)
        with self.assertRaises(ValueError):
            replay(["True"] * 4, self.rules, "tenant-isolation", self.domain)
        with self.assertRaisesRegex(ValueError, "non-Boolean"):
            boolean_model({"model": ["bogus"] * 5, "status": "sat", "check_ms": 0.0})
        request = oracle.concretize(dict.fromkeys(oracle.FACT_KEYS, True))
        request["resource"]["locked"] = 1
        with self.assertRaises(ValidationError):
            self.domain.validate(request)

    def test_observation(self) -> None:
        """Failures and successful observations leave original diagnostics intact."""

        def timeout(*_args: object) -> bool:
            """Simulate a runtime deadline independently of solver timeouts."""
            raise subprocess.TimeoutExpired("opa", 10)

        rows: Batch = {
            "baseline": {
                "positive": {
                    "model": ["True"] * 5,
                    "status": "sat",
                    "check_ms": 0.0,
                }
            }
        }
        original = copy.deepcopy(rows)
        policies = {"baseline": self.rules}
        observed = observe_batch(policies, rows, self.domain, lambda *_: False)
        self.assertFalse(observed["baseline"]["positive"]["opa_agrees"])
        with self.assertRaisesRegex(RuntimeError, "baseline/positive"):
            observe_batch(policies, rows, self.domain, timeout)
        self.assertEqual(rows, original)


class ProofControls(unittest.TestCase):
    """Exercise statement comparison independently of proof construction."""

    def setUp(self) -> None:
        """Use only the trusted module and locally built worker."""
        self.source = Path(__file__).with_name("Spike.lean").read_text()
        self.tools = Tools("lean", Path("lean/.lake/build/bin/polean-audit").resolve())

    def test_weaker_goal(self) -> None:
        """A weaker theorem replays but mismatches the expected statement."""
        weakened = self.source.replace(
            "reconstructed : isolation := by", "reconstructed : True := by"
        )
        weakened = weakened.replace(
            "  intro t w a o l\n  cases t <;> simp [reference]", "  trivial"
        )
        report, _ = measure(weakened, self.tools)
        self.assertEqual(report["replay"]["status"], "accepted")
        self.assertEqual(
            report["roots"][0]["declaration"]["statement"],
            {"const": ["True"], "levels": []},
        )
        self.assertNotEqual(report, expected())

    def test_wrong_split(self) -> None:
        """An incomplete split must leave a specific open proof obligation."""
        wrong = self.source.replace(
            "cases t <;> simp [reference]", "cases w <;> simp [reference]"
        )
        with self.assertRaisesRegex(RuntimeError, "unsolved goals"):
            measure(wrong, self.tools)
