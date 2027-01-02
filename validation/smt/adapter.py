"""Run named-assumption queries with Z3Py or cvc5.pythonic.

The timing harness supplies the backend and clock. No result is evidence.
"""

from collections.abc import Callable, Sequence
from time import perf_counter_ns
from typing import Literal, NotRequired, Protocol, TypedDict, cast

import cvc5.pythonic as cvc
import z3

from .model import BooleanText

Clock = Callable[[], int]
Status = Literal["sat", "unsat", "unresolved"]
Engine = z3.Solver | cvc.Solver
Term = z3.ExprRef | cvc.ExprRef


class SolverAPI(Protocol):
    """Common expression constructors exposed by Z3Py and cvc5.pythonic.

    Attributes
    ----------
    Solver : type
        Backend constructor for a fresh query.
    Bools : Callable
        Construct the ordered fact variables from space-separated names.
    Bool : Callable
        Construct a named assumption.
    BoolVal : Callable
        Embed a Boolean constant for the empty policy.
    Int : Callable
        Construct the synthetic amount variable.
    Not : Callable
        Negate a predicate.
    And : Callable
        Conjoin the atoms of one rule.
    Or : Callable
        Combine the rule bodies.
    Implies : Callable
        Guard a query premise with a named assumption.
    """

    Solver: type[z3.Solver] | type[cvc.Solver]
    Bools: Callable[[str], list[Term]]
    Bool: Callable[[str], Term]
    BoolVal: Callable[[bool], Term]
    Int: Callable[[str], z3.ArithRef | cvc.ArithRef]
    Not: Callable[[Term], Term]
    And: Callable[..., Term]
    Or: Callable[..., Term]
    Implies: Callable[[Term, Term], Term]


class Row(TypedDict):
    """One diagnostic, with a decimal model for the integer probe only.

    Attributes
    ----------
    status : Status
        Search outcome, independent of any proof or witness validation.
    check_ms : float
        Wall time inside the solver check, in milliseconds.
    model : list[str], optional
        Present for sat. Five Boolean strings in fact order or one decimal
        amount for the synthetic query.
    core : list[str], optional
        Sorted assumption names returned for unsat.
    opa_agrees : bool, optional
        Added after OPA observes a concrete policy model. Absent for the
        numeric probe and for searches without a witness.
    """

    status: Status
    check_ms: float
    model: NotRequired[list[str]]
    core: NotRequired[list[str]]
    opa_agrees: NotRequired[bool]


Batch = dict[str, dict[str, Row]]


def elapsed(start: int, clock: Clock = perf_counter_ns) -> float:
    """Report wall milliseconds, retaining sub-millisecond checks.

    Parameters
    ----------
    clock : Clock
        Monotonic nanosecond timer.
    start : int
        Start time from perf_counter_ns.

    Returns
    -------
    float
        Elapsed milliseconds.
    """
    return round((clock() - start) / 1e6, 4)


def solver(api: SolverAPI) -> Engine:
    """Give each query fresh state and a one-second internal time limit.

    Parameters
    ----------
    api : SolverAPI
        Z3Py or cvc5.pythonic module.

    Returns
    -------
    Engine
        Fresh solver with assumption tracking.
    """
    engine = api.Solver()
    if api is z3:
        engine.set(timeout=1000)
    else:
        engine.set("tlimit-per", 1000)
        engine.set("produce-unsat-assumptions", "true")
    return engine


def check(engine: Engine, labels: list[Term]) -> Status:
    """Map interrupted or incomplete search to no answer.

    Parameters
    ----------
    engine : Engine
        Configured solver instance.
    labels : list[Term]
        Named assumptions enabled for this check.

    Returns
    -------
    Status
        Search status, unresolved for timeout or unknown.
    """
    try:
        status = str(engine.check(*labels))
    except TimeoutError:
        return "unresolved"
    if status == "sat":
        return "sat"
    return "unsat" if status == "unsat" else "unresolved"


def _assumption_names(engine: Engine) -> list[str]:
    """Read the named assumptions after unsat using the backend's own API."""
    if isinstance(engine, z3.Solver):
        return sorted(map(str, engine.unsat_core()))
    backend = engine.solver
    if backend is None:
        raise RuntimeError("uninitialized cvc5 backend")
    return sorted(map(str, backend.getUnsatAssumptions()))


def search(
    api: SolverAPI,
    variables: Sequence[Term],
    clauses: list[Term],
    clock: Clock = perf_counter_ns,
) -> Row:
    """Guard each premise by a named assumption, then project a core or model.

    Parameters
    ----------
    clock : Clock
        Monotonic nanosecond timer.
    api : SolverAPI
        Z3Py or cvc5.pythonic module.
    variables : Sequence[Term]
        Projection order for a satisfying assignment.
    clauses : list[Term]
        Conjuncts to guard with p0, p1 and so on.

    Returns
    -------
    Row
        Status and check_ms, plus model for sat or core for unsat.
        Models contain Boolean strings or a single decimal integer.
    """
    engine = solver(api)
    labels = [api.Bool(f"p{i}") for i in range(len(clauses))]
    for label, clause in zip(labels, clauses, strict=True):
        engine.add(api.Implies(label, clause))
    start = clock()
    status = check(engine, labels)
    row: Row = {"status": status, "check_ms": elapsed(start, clock)}
    if status == "sat":
        model = engine.model()
        row["model"] = [str(model.eval(v, model_completion=True)) for v in variables]
    if status == "unsat":
        row["core"] = _assumption_names(engine)
    return row


def boolean_model(row: Row) -> list[BooleanText]:
    """Decode a five-fact projection before concrete replay.

    Parameters
    ----------
    row : Row
        Satisfiable policy query, never a numeric query.

    Returns
    -------
    list[BooleanText]
        Ordered Boolean literals. Replay checks arity.

    Raises
    ------
    ValueError
        A projected value is not a Boolean literal.
    """
    values = row["model"]
    if any(value not in ("True", "False") for value in values):
        raise ValueError("non-Boolean model")
    return cast("list[BooleanText]", values)
