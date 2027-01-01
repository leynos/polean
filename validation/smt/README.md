# SMT proof discovery for tenant-write

**Decision for [issue 97](https://github.com/leynos/polean/issues/97).** Keep
enumeration. Even the time inside either solver exceeded a scan that answered
all seven questions for all seven policies. The only search win was against
linear enumeration of a synthetic integer range. The endpoint follows directly
from the inequalities. No first-profile dependency, grammar extension or
roadmap change follows from this spike.

## Reproduce the experiment

From the repository root on x86-64 Linux, use the pinned tool archives in
[toolchain-pins.json](../../toolchain-pins.json) and a fresh Python process.
The first installation needs network access. The commands assume Bash and one
installed version per tool under the local tool directory.

```bash
make tools PYTHON="$(uv python find 3.14)"
export PATH="$(echo "$PWD"/.polean/tools/lean/*/bin):$(echo "$PWD"/.polean/tools/opa/*):$PATH"
(cd lean && lake build polean-audit)
make -f validation/smt/Makefile report
python3 validation/smt/replay.py  # CPython 3.12.15
```

Run `make design-check` with the [validation dependencies](../requirements.txt)
to check the fixtures and request abstraction separately.
[Search](../smt_spike.py) reads the seven reviewed
[IR fixtures](../../examples/tenant-write/policy.json) directly. Each JSON line
includes per-query times, models, cores and separate OPA observations.
[Replay](replay.py) prints a combined check and five rounds of isolated proof
timings. The [report target](Makefile) automatically runs the test suite before
generating `.polean/search.jsonl`. A failed test prevents a new report. To run
only the suite, use `make -f validation/smt/Makefile test`. The suite uses
pytest 8.4.2 and Hypothesis 6.168.5 and sets `POLEAN_SMT_TEST=1`. It runs
[search and process controls](test_spike.py), [proof controls and both command workflows](test_replay.py),
including the weakened theorem and failed reconstruction. Neither `make test`
nor CI runs this opt-in suite. A failed check stops its command. No production
verifier consumes output.

## What was measured

[The design harness](../validate_design.py) stands in for the future Lean
evaluator and finite checker. One pass over all 32 Boolean vectors per policy
records every violating vector and every grant. Both solver adapters build the
same disjunction of rule conjunctions. Empty policy means false and `unlocked`
means the complement of `locked`. The query conjoins a claim's antecedent with
the negation of its consequent. A separate positive query asks for any grant.
One grant cannot establish universal availability.

The following list gives **all** refuted claims. All other cells passed
enumeration. Z3 and cvc5 each matched 42/42 claim outcomes and 7/7 grant
searches in each of five repetitions.

- The reference policy had no failures.
- `cross-tenant-admin` failed `tenant-isolation`.
- `non-write-admin` failed `write-only`.
- `locked-owner` failed `locked-requires-admin`.
- `unowned-unlocked` failed `admin-or-owner`.
- `admin-only` failed `owner-write-available`.
- `deny-all` failed both `admin-write-available` and
  `owner-write-available`. It alone had no grant.

Each solver supplied seven violations and six positive examples per pass. Every
model was concretized, checked against the request schema, projected back to
the five facts and re-evaluated by both the concrete and abstract interpreters.
The relevant claim or grant was checked again. OPA 1.21.2 agreed on all 65
decisions per solver, including repeated examples. Regorus was not run as an
evaluator. These observations cannot establish either translation correctness
or runtime equivalence.

The separate integer example has domain 0 through 4,194,303. The policy allows
amounts at least 4,194,302 while the requirement demands at least 4,194,303.
Both solvers and an ascending scan found 4,194,302 in 5/5 runs. Checking
equality with this unique in-domain violation also checks the original
inequalities. Direct subtraction of one from the requirement threshold suffices
here. This example has no Rego encoding.

### Wall time and variation

The measurements below use the search and Lean sources committed in
[0c1b53a](https://github.com/leynos/polean/commit/0c1b53ad51878315ceb6715226b6150830469744)
on 26 December 2026 after separating the adapters. Each sample includes the
first run in its series. The individual measurements follow the proof results.

Milliseconds, median (minimum–maximum) across five sequential runs on a shared
host. Each batch used 49 fresh solver instances with a 1,000 ms internal limit
per check. The check sum excludes encoding, extraction and witness validation.
The batch includes those costs and excludes Python imports, fixture loading,
the extra core experiment and OPA (10 seconds per call). The baseline records
all hits without concrete replay, so the check sum is also useful for
comparison.

- Enumeration took 1.66 (1.59–2.50). The numeric scan took 144.65
  (141.12–149.00).
- Z3 took 8.07 (7.94–21.34) inside checks and 48.93 (46.90–107.74) per batch.
  Numeric search took 0.94 (0.82–2.92), including 0.24 (0.18–1.58) inside the
  check.
- cvc5 took 10.66 (9.90–11.80) inside checks and 68.38 (63.00–120.65) per
  batch. Numeric search took 1.41 (1.28–2.90), including 0.36 (0.32–0.77)
  inside the check.

These are small, fixed-order samples, with Z3 first. They support a comparison
with enumeration here, not a general ranking of solvers.

## Hints, proofs and failures

The [solver adapter](adapter.py) guards clause N from the
[query builder](queries.py) with assumption `pN`. Z3's unsat core and cvc5's
unsat assumptions selected the same names on all 36 unsatisfiable queries per
pass. For reference isolation, adding a third premise that the resource is
locked left only `p0` (grant) and `p1` (tenant mismatch). Removing either
essential premise made the reduced query satisfiable. A core need not be
minimal. This one suggests trying the tenant split first, but the common guard
is also visible in both rules.

[Spike.lean](Spike.lean) contains fixed, hand-written stand-ins for two IR
fixtures and their expected propositions. The core supports the hand-written
tactic. No solver proof or text was imported. Both `reconstructed` and
`exhaustive` took two tactic lines after the statement. The former splits one
Boolean and simplifies. The latter splits five and decides 32 leaves. The
refutation took one line. These counts measure authored proof steps by line,
excluding definitions and the harness. No author time saving was established.

Both solvers returned false, true, true, false, false in fact order for the
cross-tenant violation. The fixed concrete request uses different tenants, a
write by an administrator, unequal subject and owner identifiers and an
unlocked resource. Lean's `refuted` proves that this request receives a grant
despite unequal tenants in the hand-transcribed mutant.

Lean 4.35.0 compiled and audited the three roots together once to check
coverage. Each of five subsequent rounds ran the following jobs in order, each
in a fresh directory with identical definitions and only the named proof. All
three paths matched their independent reports in 5/5 attempts each. Times in
milliseconds give the median (minimum–maximum).

- `reconstructed` took 1,724 (796–3,937) to compile and 2,383 (1,534–6,167) for
  kernel replay and audit.
- `exhaustive` took 1,704 (958–2,056) to compile and 3,463 (1,324–5,861) for
  kernel replay and audit.
- `refuted` took 1,790 (944–3,719) to compile and 2,280 (1,593–5,283) for
  kernel replay and audit.

Each invocation includes process start-up and has a 60-second timeout.
Compilation includes elaboration and proof construction. Replay includes module
loading and axiom collection. The worker build, combined check and negative
controls are excluded. The ranges overlap substantially, so these measurements
do not establish a repeatable saving from reconstruction.

Individual wall times in milliseconds, rounded to three decimal places, appear
in execution order within each series. The summaries above use the unrounded
values.

```text
Series                       Run 1     Run 2     Run 3     Run 4     Run 5
Enumeration                  2.159     2.497     1.665     1.593     1.599
Scan                       141.122   148.997   144.650   148.366   141.472
z3 checks                   21.336     8.350     7.940     8.056     8.071
z3 batch                   107.739    50.779    48.934    48.711    46.900
z3 numeric                   2.920     1.063     0.901     0.942     0.818
z3 numeric check             1.581     0.247     0.192     0.235     0.183
cvc5 checks                 11.803    11.611    10.385    10.656     9.899
cvc5 batch                 120.648    71.798    68.380    68.007    63.003
cvc5 numeric                 2.903     1.840     1.391     1.276     1.413
cvc5 numeric check           0.771     0.320     0.364     0.321     0.357
reconstructed compile      796.443  1723.931  2450.348  3936.660  1613.243
reconstructed audit       1533.984  6166.831  2464.329  2383.481  2371.537
exhaustive compile         993.194  1929.795   957.507  2055.546  1703.828
exhaustive audit          2345.883  5861.316  1323.506  4269.489  3463.220
refuted compile           1789.622  1681.625   943.628  3719.094  2890.497
refuted audit             5283.132  2280.335  1759.796  3659.200  1592.571
```

[The audit worker](../../lean/README.md) replayed the module and collected
transitive axioms. The experiment compares the entire report with independent
expectations for the pinned build, module, root names, theorem kinds, statement
trees and axioms. Only `reconstructed` used `propext`. The named propositions
depend on the trusted definitions in this fixed file. Changing a definition
behind the same name would evade a name-only comparison. The opt-in suite
demonstrates this by replacing the body of `violation` with `True`. The report
still matches. The suite separately asks Lean to check both proposition bodies
against independent expressions by definitional equality. This rejects the
altered body. These checks are outside the timed jobs and still depend on the
reviewed policy functions and example request. This exercise assumes reviewed
source, local tool integrity and truthful reports. It omits production
isolation and Rust settlement and issues **no accepted evidence**. Any future
acceptance still requires independently fixed semantics and literal policy
data, exact statement and root coverage, kernel replay, the existing axiom
audit and Rust settlement under
[ADR 0002](../../docs/adrs/adr-0002-first-profile-assurance-boundary.md) and the
[technical design](../../docs/technical-design.md).

The control replacing isolation with `True` replayed but failed statement
comparison. Splitting on the action instead left unsolved goals. Neither is a
refutation. Short, malformed and spurious vectors and a numeric lock field were
rejected. Injected unknown and timeout responses remained unresolved. Actual
search disagreement aborts measurement, leaving enumeration available
independently. No solver verdict, generated axiom or native decision procedure
settles a claim.

## Tool compatibility and scope

- [lean-smt][]
  translates goals to cvc5 and reconstructs proofs that may leave holes. Its
  inspected head pins Lean 4.37.0. The [4.35.0 revision][] matches Polean's
  compiler and requires lean-auto, lean-cvc5 and Mathlib. This is a manifest
  comparison only. Building that graph, closing residual goals and replaying
  all non-toolchain imports within budget remain untested. This path supplies
  no Z3 reconstruction result.
- Direct Z3 access exposed typed model evaluation, named assumptions and
  cores. Bayleaf's [solver interface][] accepts SMT-LIB, flag names and a
  counterexample switch. Its [result][] exposes status, failing flag indices,
  resource count, uncertainty and optional error and counterexample strings.
  Failing flags cannot replace named unsat cores. That interface would add
  parsing and adaptation without providing typed projections or a Lean
  certificate.

For **each of Z3 and cvc5**, **reject** first-profile per-policy proof search
and witness discovery. **Reject** verdict-based settlement in every profile.
**Defer** core-guided lemma discovery and reconstruction for reusable profile
proofs. Those proofs must establish abstraction, concretization and checker
soundness once for all admitted policies. A shorter case split on one policy
demonstrates none of those results. **Defer** bounded numeric search until a
real larger domain defeats simpler boundary analysis. The smallest useful retry
would compare offline witness generation against that analysis, with
independent concrete replay. **Reject** adding Bayleaf for this use. No
capability warrants production integration on these measurements.

[lean-smt]: https://github.com/ufmg-smite/lean-smt/tree/412049cbdcb2c2c099462254dcecb7b7ae20d55e

[4.35.0 revision]: https://github.com/ufmg-smite/lean-smt/blob/8e85c2e25b0f2b67aa0afc8f8896a1f28069accd/lakefile.lean

[solver interface]: https://github.com/ontospace/bayleaf/blob/23eceb469d26ffc55874639f2856a4c871df0b11/crates/bayleaf-smt/src/solver.rs

[result]: https://github.com/ontospace/bayleaf/blob/23eceb469d26ffc55874639f2856a4c871df0b11/crates/bayleaf-smt/src/z3.rs
