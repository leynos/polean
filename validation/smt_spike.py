"""Opt-in issue 97 experiment. Solver results are search diagnostics only."""

import itertools
import json
import subprocess
from pathlib import Path
from time import perf_counter_ns
from unittest.mock import Mock

import cvc5.pythonic as cvc
import validate_design as oracle
import z3
from harness import require
from jsonschema import Draft202012Validator, ValidationError

KEYS = oracle.FACT_KEYS
TASKS = (*oracle.CLAIM_IDS, "positive")
LIMIT = 2**22 - 1
DOMAIN = Draft202012Validator(
    json.loads(Path("contracts/request.schema.json").read_text())
)


def elapsed(start):
    """Report wall milliseconds, retaining sub-millisecond checks."""
    return round((perf_counter_ns() - start) / 1e6, 4)


def matches(task, facts, decision):
    """Look for a violation of a universal implication or an actual grant."""
    return decision if task == "positive" else not oracle.claims(facts, decision)[task]


def enumerate_policy(rules):
    """Share one scan across all six claims and the positive search."""
    hits = {task: [] for task in TASKS}
    for bits in itertools.product((False, True), repeat=5):
        facts = dict(zip(KEYS, bits, strict=True))
        decision = oracle.eval_facts(rules, facts)
        for task in TASKS:
            if matches(task, facts, decision):
                hits[task].append(facts)
    return hits


def premises(api, rules, task):
    """Encode the closed disjunction and each negated implication independently."""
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


def solver(api):
    """Give each query fresh state and a one-second internal time limit."""
    engine = api.Solver()
    if api is z3:
        engine.set(timeout=1000)
    else:
        engine.set("tlimit-per", 1000)
        engine.set("produce-unsat-assumptions", "true")
    return engine


def check(engine, labels):
    """Map interrupted or incomplete search to no answer."""
    try:
        status = str(engine.check(*labels))
    except TimeoutError:
        return "unresolved"
    return status if status in ("sat", "unsat") else "unresolved"


def search(api, variables, clauses):
    """Guard each premise by a named assumption, then project a core or model."""
    engine = solver(api)
    labels = [api.Bool(f"p{i}") for i in range(len(clauses))]
    for label, clause in zip(labels, clauses, strict=True):
        engine.add(api.Implies(label, clause))
    start = perf_counter_ns()
    status = check(engine, labels)
    row = {"status": status, "check_ms": elapsed(start)}
    if status == "sat":
        model = engine.model()
        row["model"] = [str(model.eval(v, model_completion=True)) for v in variables]
    if status == "unsat":
        core = engine.unsat_core() if api is z3 else engine.solver.getUnsatAssumptions()
        row["core"] = sorted(map(str, core))
    return row


def replay(bits, rules, task):
    """Reject malformed or spurious models before any source-runtime comparison."""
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


def observe_opa(folder, request, decision):
    """Record runtime correspondence separately from the model result."""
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


def compare(api, rules, hits):
    """Count only independently reproduced results as matches."""
    rows = {}
    for task, expected in hits.items():
        variables, clauses = premises(api, rules, task)
        row = search(api, variables, clauses)
        require(row["status"] == ("sat" if expected else "unsat"), task)
        if expected:
            replay(row["model"], rules, task)
        rows[task] = row
    return rows


def split_hint(api, rules):
    """Test whether a core can discard a distractor before a tenant split."""
    variables, clauses = premises(api, rules, "tenant-isolation")
    row = search(api, variables, [*clauses, variables[4]])
    require(row.get("core") == ["p0", "p1"], "unexpected split hint")
    require(search(api, variables, clauses[1:])["status"] == "sat", "omitted grant")
    require(search(api, variables, clauses[:1])["status"] == "sat", "omitted mismatch")
    return row


def numeric(api):
    """Find a one-unit overgrant at the upper end of a synthetic domain."""
    amount = api.Int("amount")
    row = search(
        api,
        [amount],
        [amount >= 0, amount <= LIMIT, amount >= LIMIT - 1, amount < LIMIT],
    )
    require(row.get("model") == [str(LIMIT - 1)], "numeric violation missing")
    return row


def scan():
    """Enumerate all amounts to find the first overgrant without SMT."""
    return next(x for x in range(LIMIT + 1) if x >= LIMIT - 1 and x < LIMIT)


def controls(rules):
    """Incomplete searches and invalid requests must never count as witnesses."""
    engine = Mock()
    engine.check.return_value = "unknown"
    require(check(engine, []) == "unresolved", "unknown")
    engine.check.side_effect = TimeoutError
    require(check(engine, []) == "unresolved", "timeout")
    for bits in (["True"] * 5, ["True"] * 4, ["bogus"] * 5):
        try:
            replay(bits, rules, "tenant-isolation")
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


def observe_batch(policies, rows):
    """Keep process start-up and runtime observations outside search timings."""
    for key, tasks in rows.items():
        folder = Path(oracle.policy_folder(key))
        for task, row in tasks.items():
            if "model" in row:
                request, decision = replay(row["model"], policies[key], task)
                row["opa_agrees"] = observe_opa(folder, request, decision)


def run(policies):
    """Measure whole batches separately from calls to check and OPA."""
    start = perf_counter_ns()
    hits = {name: enumerate_policy(rules) for name, rules in policies.items()}
    result = {"enum_ms": elapsed(start)}
    for name, tasks in hits.items():
        failures = {k for k in oracle.CLAIM_IDS if tasks[k]}
        require(failures == oracle.EXPECTED_FAILURES[name], name)
        require(bool(tasks["positive"]) == (name != "deny-all"), name)
    start = perf_counter_ns()
    require(scan() == LIMIT - 1, "threshold")
    result["scan_ms"] = elapsed(start)
    for name, api in [("z3", z3), ("cvc5", cvc)]:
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
