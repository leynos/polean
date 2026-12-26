"""Build the same closed-IR search with Z3Py or cvc5.pythonic.

The timing harness supplies the backend and clock. No result is evidence.
"""

from collections.abc import Callable, Sequence
from time import perf_counter_ns
from typing import Literal, NotRequired, Protocol, TypedDict, cast

import cvc5.pythonic as cvc
import z3
from harness import require

from .model import KEYS, LIMIT, BooleanText, Rules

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


def premises(api: SolverAPI, rules: Rules, task: str) -> tuple[list[Term], list[Term]]:
    """Encode the closed disjunction and each negated implication independently.

    Parameters
    ----------
    api : SolverAPI
        Z3Py or cvc5.pythonic module.
    rules : Rules
        Closed rule bodies in fixture order.
    task : str
        Claim identifier or positive grant search.

    Returns
    -------
    tuple[list[Term], list[Term]]
        Projection variables and ordered search conjuncts.
    """
    variables = api.Bools(" ".join(KEYS))
    t, w, a, o, locked = variables
    atoms = dict(zip(KEYS, variables, strict=True), unlocked=api.Not(locked))
    bodies = [api.And(*[atoms[key] for key in rule]) for rule in rules]
    grant = api.Or(*bodies) if bodies else api.BoolVal(False)
    goals = {
        "tenant-isolation": [grant, api.Not(t)],
        "write-only": [grant, api.Not(w)],
        "locked-requires-admin": [grant, locked, api.Not(a)],
        "admin-or-owner": [grant, api.Not(a), api.Not(o)],
        "admin-write-available": [t, w, a, api.Not(grant)],
        "owner-write-available": [t, w, o, api.Not(locked), api.Not(grant)],
        "positive": [grant],
    }
    return variables, goals[task]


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


def split_hint(api: SolverAPI, rules: Rules, clock: Clock = perf_counter_ns) -> Row:
    """Test whether a core can discard a distractor before a tenant split.

    Parameters
    ----------
    clock : Clock
        Monotonic nanosecond timer.
    api : SolverAPI
        Z3Py or cvc5.pythonic module.
    rules : Rules
        Closed rule bodies in fixture order.

    Returns
    -------
    Row
        Core from the query with the extra lock premise.

    Raises
    ------
    AssertionError
        If an experiment invariant fails.
    """
    variables, clauses = premises(api, rules, "tenant-isolation")
    row = search(api, variables, [*clauses, variables[4]], clock)
    require(row.get("core") == ["p0", "p1"], "unexpected split hint")
    require(
        search(api, variables, clauses[1:], clock)["status"] == "sat", "omitted grant"
    )
    require(
        search(api, variables, clauses[:1], clock)["status"] == "sat",
        "omitted mismatch",
    )
    return row


def numeric(api: SolverAPI, clock: Clock = perf_counter_ns) -> Row:
    """Find a one-unit overgrant at the upper end of a synthetic domain.

    Parameters
    ----------
    clock : Clock
        Monotonic nanosecond timer.
    api : SolverAPI
        Z3Py or cvc5.pythonic module.

    Returns
    -------
    Row
        Diagnostic containing the unique decimal amount.

    Raises
    ------
    AssertionError
        If an experiment invariant fails.
    """
    amount = api.Int("amount")
    row = search(
        api,
        [amount],
        [amount >= 0, amount <= LIMIT, amount >= LIMIT - 1, amount < LIMIT],
        clock,
    )
    require(row.get("model") == [str(LIMIT - 1)], "numeric violation missing")
    return row
