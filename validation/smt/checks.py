"""Validate enumeration and solver answers against the fixture expectations.

The CLI binds the process and schema dependencies before starting a batch.
"""

from collections.abc import Callable
from dataclasses import dataclass
from time import perf_counter_ns

import validate_design as oracle
from harness import require
from jsonschema.protocols import Validator

from .adapter import Clock, Row, SolverAPI, boolean_model, elapsed, search
from .model import LIMIT, Hits, Policies, Request, Rules, enumerate_policy, replay, scan
from .queries import premises


@dataclass(frozen=True)
class Experiment:
    """Dependencies shared by all policy comparisons in one run.

    Attributes
    ----------
    domain : Validator
        Concrete request validator.
    observe : Callable
        Independent runtime observer, excluded from search timing.
    split_fixture : str
        Policy on which to test the isolation hint.
    clock : Clock
        Monotonic nanosecond timer.
    """

    domain: Validator
    observe: Callable[[str, Request, bool], bool]
    split_fixture: str
    clock: Clock = perf_counter_ns


def compare(
    api: SolverAPI, rules: Rules, hits: Hits, experiment: Experiment
) -> dict[str, Row]:
    """Count only independently reproduced results as matches.

    Parameters
    ----------
    api : SolverAPI
        Z3Py or cvc5.pythonic module.
    rules : Rules
        Closed rule bodies in fixture order.
    experiment : Experiment
        Request schema and timer for the comparison.
    hits : Hits
        Violations and grants from enumeration.

    Returns
    -------
    dict[str, Row]
        One checked diagnostic per target.

    Raises
    ------
    AssertionError
        If an experiment invariant fails.
    """
    rows = {}
    for task, expected in hits.items():
        variables, clauses = premises(api, rules, task)
        row = search(api, variables, clauses, experiment.clock)
        require(row["status"] == ("sat" if expected else "unsat"), task)
        if expected:
            replay(boolean_model(row), rules, task, experiment.domain)
        rows[task] = row
    return rows


def control(
    policies: Policies, clock: Clock, *, negative_fixture: str
) -> tuple[dict[str, Hits], float, float]:
    """Check all expected failure sets before starting any solver.

    Parameters
    ----------
    policies : Policies
        Closed rules by fixture.
    clock : Clock
        Nanosecond timer.
    negative_fixture : str
        Only fixture expected to have no positive witness.

    Returns
    -------
    tuple[dict[str, Hits], float, float]
        Oracle results, enumeration milliseconds and numeric scan milliseconds.
    """
    start = clock()
    hits = {name: enumerate_policy(rules) for name, rules in policies.items()}
    enum_ms = elapsed(start, clock)
    for name, tasks in hits.items():
        failures = {k for k in oracle.CLAIM_IDS if tasks[k]}
        require(failures == oracle.EXPECTED_FAILURES[name], f"{name}: claims")
        require(bool(tasks["positive"]) == (name != negative_fixture), f"{name}: grant")
    start = clock()
    require(scan() == LIMIT - 1, "threshold")
    return hits, enum_ms, elapsed(start, clock)
