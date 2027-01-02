"""Enumerate the fixture domain and recheck models independently of the solvers.

Both scan and enumerate_policy are solver-free baselines. The integer scan
shares no policy syntax with the five-fact control. No runtime is invoked.
"""

import itertools
from collections.abc import Sequence
from typing import Any, Literal

import validate_design as oracle
from harness import require
from jsonschema.protocols import Validator

Rules = list[list[str]]
Facts = dict[str, bool]
Hits = dict[str, list[Facts]]
Policies = dict[str, Rules]
Request = dict[str, Any]
BooleanText = Literal["True", "False"]
KEYS = oracle.FACT_KEYS
TASKS = (*oracle.CLAIM_IDS, "positive")
LIMIT = 2**22 - 1


def matches(task: str, facts: Facts, decision: bool) -> bool:
    """Look for a violation of a universal implication or an actual grant.

    Parameters
    ----------
    task : str
        Claim identifier or positive grant search.
    facts : Facts
        Five Boolean facts.
    decision : bool
        Original model decision.

    Returns
    -------
    bool
        Whether the search target holds for this vector.
    """
    return decision if task == "positive" else not oracle.claims(facts, decision)[task]


def enumerate_policy(rules: Rules) -> Hits:
    """Share one scan across all six claims and the positive search.

    Parameters
    ----------
    rules : Rules
        Closed rule bodies in fixture order.

    Returns
    -------
    Hits
        All satisfying vectors per search target.
    """
    hits = {task: [] for task in TASKS}
    for bits in itertools.product((False, True), repeat=5):
        facts = dict(zip(KEYS, bits, strict=True))
        decision = oracle.eval_facts(rules, facts)
        for task in TASKS:
            if matches(task, facts, decision):
                hits[task].append(facts)
    return hits


def replay(
    bits: Sequence[BooleanText], rules: Rules, task: str, domain: Validator
) -> tuple[Request, bool]:
    """Reject malformed or spurious models before any source-runtime comparison.

    Parameters
    ----------
    domain : Validator
        Schema for the concrete request.
    bits : Sequence[BooleanText]
        Five True or False strings in FACT_KEYS order.
    rules : Rules
        Closed rule bodies in fixture order.
    task : str
        Claim identifier or positive grant search.

    Returns
    -------
    tuple[Request, bool]
        Validated request and its concrete decision.

    Raises
    ------
    ValueError
        The projection has the wrong length.
    AssertionError
        If an experiment invariant fails.
    """
    facts = dict(
        zip(KEYS, ({"True": True, "False": False}[b] for b in bits), strict=True)
    )
    request = oracle.concretize(facts)
    domain.validate(request)
    require(oracle.facts_of(request) == facts, "round trip")
    decision = oracle.eval_request(rules, request)
    require(decision == oracle.eval_facts(rules, facts), "model disagreement")
    require(matches(task, facts, decision), "spurious witness")
    return request, decision


def scan() -> int:
    """Enumerate all amounts to find the first overgrant without SMT.

    Returns
    -------
    int
        First violating amount.
    """
    return next(x for x in range(LIMIT + 1) if x >= LIMIT - 1 and x < LIMIT)
