"""Opt-in issue 97 experiment. Solver results are search diagnostics only.

Run ``python validation/smt_spike.py`` from the repository root with the
packages and OPA on PATH as described in smt/README.md. Each line compares
one complete pair of solver batches with independent enumeration.
"""

import itertools
import json
import subprocess
from collections.abc import Callable, Sequence
from pathlib import Path
from time import perf_counter_ns
from typing import Any, Literal, NotRequired, Protocol, TypedDict, cast
from unittest.mock import Mock

import cvc5.pythonic as cvc
import validate_design as oracle
import z3
from harness import require
from jsonschema import Draft202012Validator, ValidationError

Rules = list[list[str]]
Facts = dict[str, bool]
Hits = dict[str, list[Facts]]
Policies = dict[str, Rules]
Request = dict[str, Any]
BooleanText = Literal["True", "False"]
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

KEYS = oracle.FACT_KEYS
TASKS = (*oracle.CLAIM_IDS, "positive")
LIMIT = 2**22 - 1
DOMAIN = Draft202012Validator(
    json.loads(Path("contracts/request.schema.json").read_text())
)


def elapsed(start: int) -> float:
    """Report wall milliseconds, retaining sub-millisecond checks.

    Parameters
    ----------
    start : int
        Start time from perf_counter_ns.

    Returns
    -------
    float
        Elapsed milliseconds.
    """
    return round((perf_counter_ns() - start) / 1e6, 4)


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


def search(api: SolverAPI, variables: Sequence[Term], clauses: list[Term]) -> Row:
    """Guard each premise by a named assumption, then project a core or model.

    Parameters
    ----------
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
    start = perf_counter_ns()
    status = check(engine, labels)
    row: Row = {"status": status, "check_ms": elapsed(start)}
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
    """
    values = row["model"]
    if any(value not in ("True", "False") for value in values):
        raise ValueError("non-Boolean model")
    return cast("list[BooleanText]", values)


def replay(
    bits: Sequence[BooleanText], rules: Rules, task: str
) -> tuple[Request, bool]:
    """Reject malformed or spurious models before any source-runtime comparison.

    Parameters
    ----------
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
    AssertionError
        If an experiment invariant fails.
    """
    facts = dict(
        zip(KEYS, ({"True": True, "False": False}[b] for b in bits), strict=True)
    )
    request = oracle.concretize(facts)
    DOMAIN.validate(request)
    require(oracle.facts_of(request) == facts, "round trip")
    decision = oracle.eval_request(rules, request)
    require(decision == oracle.eval_facts(rules, facts), "model disagreement")
    require(matches(task, facts, decision), "spurious witness")
    return request, decision


def observe_opa(folder: Path, request: Request, decision: bool) -> bool:
    """Record runtime correspondence separately from the model result.

    Parameters
    ----------
    folder : Path
        Fixture directory containing policy.rego.
    request : Request
        Schema-checked concrete input.
    decision : bool
        Original model decision.

    Returns
    -------
    bool
        Whether OPA agrees with the original model.
    """
    result = subprocess.run(
        [
            "opa",
            "eval",
            "-f",
            "raw",
            "-d",
            str(folder / "policy.rego"),
            "--stdin-input",
            "data.authz.allow",
        ],
        input=json.dumps(request),
        capture_output=True,
        text=True,
        timeout=10,
        check=True,
    )
    return result.stdout.strip() == json.dumps(decision)


def compare(api: SolverAPI, rules: Rules, hits: Hits) -> dict[str, Row]:
    """Count only independently reproduced results as matches.

    Parameters
    ----------
    api : SolverAPI
        Z3Py or cvc5.pythonic module.
    rules : Rules
        Closed rule bodies in fixture order.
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
        row = search(api, variables, clauses)
        require(row["status"] == ("sat" if expected else "unsat"), task)
        if expected:
            replay(boolean_model(row), rules, task)
        rows[task] = row
    return rows


def split_hint(api: SolverAPI, rules: Rules) -> Row:
    """Test whether a core can discard a distractor before a tenant split.

    Parameters
    ----------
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
    row = search(api, variables, [*clauses, variables[4]])
    require(row.get("core") == ["p0", "p1"], "unexpected split hint")
    require(search(api, variables, clauses[1:])["status"] == "sat", "omitted grant")
    require(search(api, variables, clauses[:1])["status"] == "sat", "omitted mismatch")
    return row


def numeric(api: SolverAPI) -> Row:
    """Find a one-unit overgrant at the upper end of a synthetic domain.

    Parameters
    ----------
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
    )
    require(row.get("model") == [str(LIMIT - 1)], "numeric violation missing")
    return row


def scan() -> int:
    """Enumerate all amounts to find the first overgrant without SMT.

    Returns
    -------
    int
        First violating amount.
    """
    return next(x for x in range(LIMIT + 1) if x >= LIMIT - 1 and x < LIMIT)


def controls(rules: Rules) -> None:
    """Incomplete searches and invalid requests must never count as witnesses.

    Parameters
    ----------
    rules : Rules
        Closed rule bodies in fixture order.

    Raises
    ------
    AssertionError
        If an experiment invariant fails.
    """
    engine = Mock()
    engine.check.return_value = "unknown"
    require(check(engine, []) == "unresolved", "unknown")
    engine.check.side_effect = TimeoutError
    require(check(engine, []) == "unresolved", "timeout")
    for bits in (["True"] * 5, ["True"] * 4, ["bogus"] * 5):
        try:
            replay(
                boolean_model({"model": bits, "status": "sat", "check_ms": 0.0}),
                rules,
                "tenant-isolation",
            )
        except (AssertionError, KeyError, ValueError):
            continue
        raise AssertionError("invalid witness")
    request = oracle.concretize(dict.fromkeys(KEYS, True))
    request["resource"]["locked"] = 1
    try:
        DOMAIN.validate(request)
    except ValidationError:
        return
    raise AssertionError("non-Boolean lock")


def observe_batch(policies: Policies, rows: Batch) -> None:
    """Keep process start-up and runtime observations outside search timings.

    Parameters
    ----------
    policies : Policies
        Fixture names mapped to their IR rule lists.
    rows : Batch
        Updated in place with opa_agrees for each concrete model.
    """
    for key, tasks in rows.items():
        folder = Path(oracle.policy_folder(key))
        for task, row in tasks.items():
            if "model" in row:
                request, decision = replay(boolean_model(row), policies[key], task)
                row["opa_agrees"] = observe_opa(folder, request, decision)


def run(policies: Policies) -> dict[str, Any]:
    """Measure whole batches separately from calls to check and OPA.

    Parameters
    ----------
    policies : Policies
        Fixture names mapped to their IR rule lists.

    Returns
    -------
    dict[str, Any]
        Batch timings, diagnostic rows and runtime observations.
    """
    start = perf_counter_ns()
    hits = {name: enumerate_policy(rules) for name, rules in policies.items()}
    result: dict[str, Any] = {"enum_ms": elapsed(start)}
    for name, tasks in hits.items():
        failures = {k for k in oracle.CLAIM_IDS if tasks[k]}
        require(failures == oracle.EXPECTED_FAILURES[name], name)
        require(bool(tasks["positive"]) == (name != "deny-all"), name)
    start = perf_counter_ns()
    require(scan() == LIMIT - 1, "threshold")
    result["scan_ms"] = elapsed(start)
    # Both modules expose these constructors dynamically. Keep the cast at
    # the adapter boundary and construct each query with just one backend.
    for name, module in [("z3", z3), ("cvc5", cvc)]:
        api = cast("SolverAPI", module)
        start = perf_counter_ns()
        rows = {k: compare(api, rules, hits[k]) for k, rules in policies.items()}
        result[name] = {"batch_ms": elapsed(start), "rows": rows}
        start = perf_counter_ns()
        result[name]["numeric"] = numeric(api)
        result[name]["numeric_ms"] = elapsed(start)
        result[name]["split"] = split_hint(api, policies["baseline"])
        observe_batch(policies, rows)
    return result


if __name__ == "__main__":
    fixtures = {
        name: json.loads(
            (Path(oracle.policy_folder(name)) / "policy.json").read_text()
        )["rules"]
        for name in oracle.EXPECTED_FAILURES
    }
    controls(fixtures["baseline"])
    for _ in range(5):
        print(json.dumps(run(fixtures)), flush=True)
