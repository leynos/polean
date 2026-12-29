"""Measure search and numeric probe costs separately from observation."""

from typing import TypedDict

from .adapter import Batch, Row, SolverAPI, elapsed
from .checks import Experiment, compare
from .model import Hits, Policies
from .queries import numeric, split_hint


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


def measure_batch(
    api: SolverAPI,
    policies: Policies,
    hits: dict[str, Hits],
    experiment: Experiment,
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
        split=split_hint(api, policies[experiment.split_fixture], clock),
    )
