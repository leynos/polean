"""Time the issue 97 control and integer probe for each supplied backend.

The CLI binds the process and schema dependencies before starting a batch.
"""

from collections.abc import Callable
from dataclasses import dataclass
from time import perf_counter_ns
from typing import TypedDict

import validate_design as oracle
from harness import require
from jsonschema.protocols import Validator

from .adapter import (
    Batch,
    Clock,
    Row,
    SolverAPI,
    boolean_model,
    elapsed,
    numeric,
    premises,
    search,
    split_hint,
)
from .model import LIMIT, Hits, Policies, Request, Rules, enumerate_policy, replay, scan


@dataclass(frozen=True)
class Experiment:
    """Dependencies shared by all policy comparisons in one run.

    Attributes
    ----------
    domain : Validator
        Concrete request validator.
    observe : Callable
        Independent runtime observer, excluded from search timing.
    clock : Clock
        Monotonic nanosecond timer.
    """

    domain: Validator
    observe: Callable[[str, Request, bool], bool]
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


class BackendResult(TypedDict):
    """Results and timing boundaries for one solver.

    Attributes
    ----------
    batch_ms : float
        Search and model validation, excluding OPA.
    rows : Batch
        Queries indexed by fixture and task.
    numeric : Row
        Threshold probe diagnostic.
    numeric_ms : float
        Total cost of the numeric probe.
    split : Row
        Assumption core for the isolation hint.
    """

    batch_ms: float
    rows: Batch
    numeric: Row
    numeric_ms: float
    split: Row


def control(policies: Policies, clock: Clock) -> tuple[dict[str, Hits], float, float]:
    """Check all expected failure sets before starting any solver.

    Parameters
    ----------
    policies : Policies
        Closed rules by fixture.
    clock : Clock
        Nanosecond timer.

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
        require(failures == oracle.EXPECTED_FAILURES[name], name)
        require(bool(tasks["positive"]) == (name != "deny-all"), name)
    start = clock()
    require(scan() == LIMIT - 1, "threshold")
    return hits, enum_ms, elapsed(start, clock)


def measure_batch(
    api: SolverAPI, policies: Policies, hits: dict[str, Hits], experiment: Experiment
) -> BackendResult:
    """Time the search and numeric query separately from the split probe.

    Parameters
    ----------
    api : SolverAPI
        Backend to measure.
    policies : Policies
        Closed rules by fixture.
    hits : dict[str, Hits]
        Expected answers from the control.
    experiment : Experiment
        Domain and clock used for replay and timing.

    Returns
    -------
    BackendResult
        Checked results before runtime observation.
    """
    clock = experiment.clock
    start = clock()
    rows = {
        k: compare(api, rules, hits[k], experiment) for k, rules in policies.items()
    }
    batch_ms = elapsed(start, clock)
    start = clock()
    amount = numeric(api, clock)
    return BackendResult(
        batch_ms=batch_ms,
        rows=rows,
        numeric=amount,
        numeric_ms=elapsed(start, clock),
        split=split_hint(api, policies["baseline"], clock),
    )
