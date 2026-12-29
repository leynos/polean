"""Encode closed policy queries and isolated probes for either solver."""

from time import perf_counter_ns

from harness import require

from .adapter import Clock, Row, SolverAPI, Term, search
from .model import KEYS, LIMIT, Rules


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
