# Repository layout

Polean adopts the small Rust repository shape used by Combobulate pull request
1, then adds first-class directories for the Lean boundary, policy contracts,
example source, and design validation. Roadmap 2.1.1 delivered bounded
ingestion and the closed policy IR; roadmap 2.1.2 delivered the production
admission frontend in `src/frontend/`; later roadmap items add the model,
evidence, and oracle modules the technical design proposes.

## Paths and responsibilities

| Path                              | Responsibility                                                                                                                                                                         |
| --------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `src/lib.rs`                      | Rust crate root: the module declarations and the crate identity.                                                                                                                       |
| `src/profile.rs`                  | Profile constants: identifier, source and document budgets, and rule and atom bounds.                                                                                                  |
| `src/bounded/`                    | `read_bounded`, the size-capped reader that ingestion and later request decoding share.                                                                                                |
| `src/source/`                     | `PolicySource`: bounded, UTF-8-checked, NUL-free ingestion that preserves every kept byte.                                                                                             |
| `src/ir/model/`                   | The closed `Atom`, `Rule`, and `Policy` types and the canonical encoder, written inside `verus!`.                                                                                      |
| `src/ir/decode/`                  | The general and strict JSON decoders and their one-fault-per-input classification.                                                                                                     |
| `src/frontend/`                   | Production admission frontend: span and diagnostic vocabulary, private Regorus seam, closed AST decoder, verified recognizer and span wrapper, and the frozen tenant-write adapter.    |
| `tests/`                          | Rust integration tests for implemented public behaviour, including the retained admission evidence harness.                                                                            |
| `tests/toolchain/`                | Observations of the pinned Rust, Regorus, Lean, and OPA tuple, including the audit wire adapter, settlement, and end-to-end corpus.                                                    |
| `tests/toolchain/boundary/`       | The test-only 1.2.4 execution-boundary probe: capture kernel, supervisor, scope, launcher, platform check, and the hostile behaviours and probes.                                      |
| `tests/features/`                 | Behaviour specifications bound by `rstest-bdd`, including the execution boundary's.                                                                                                    |
| `tests/admission/`                | Retained admission evidence harness and conformance suite for production admission: corpus, properties, feature scenarios, layering guard, and compile-fail guard.                     |
| `examples/admission/`             | Admission corpus fixtures and their JSON Lines manifest; separate from the tenant-write example.                                                                                       |
| `examples/audit/`                 | Audit corpus: Lean fixtures, their JSON Lines manifest, and sample request and report documents.                                                                                       |
| `verus/`                          | Verification of the admission recognizer kernel and span derivation, the audit settlement, the boundary capture, and the canonical encoding: specifications, lemmas, and entry points. |
| `tools/`                          | Pins for the Verus release, the Z3 solver, and the prover launcher; development-only.                                                                                                  |
| `lean/`                           | Pinned Lean package: toolchain selection, Lake configuration, the smoke library, and the audit worker.                                                                                 |
| `contracts/`                      | Versioned profile, profile schema, request, policy, claims, result, CLI, and audit request and report contracts.                                                                       |
| `examples/tenant-write/`          | Baseline Rego source, policy IR fixtures (pretty-printed JSON, not canonical bytes), claims, requests, and mutations.                                                                  |
| `validation/`                     | Design-fixture checks, property checks, and witnesses; not the production checker.                                                                                                     |
| `scripts/`                        | Digest-checked toolchain provisioning, with its pytest suite in `scripts/tests/`.                                                                                                      |
| `toolchain-pins.json`             | The authoritative upstream URL, digest, size, and version of each pinned artefact.                                                                                                     |
| `.polean/tools/`                  | Untracked, digest-named install root for the provisioned OPA binary and Lean archive.                                                                                                  |
| `.verus/`                         | Untracked install root for the pinned Verus release and Z3 solver.                                                                                                                     |
| `docs/`                           | Terms of reference, technical design, guides, vocabulary, and decisions.                                                                                                               |
| `docs/contents.md`                | Canonical documentation index.                                                                                                                                                         |
| `docs/adrs/`                      | Accepted architecture decision records, named `adr-nnnn-title-slug.md`.                                                                                                                |
| `docs/rfcs/`                      | Reserved for proposed changes, named `rfc-nnnn-title-slug.md`; none are committed yet.                                                                                                 |
| `.github/workflows/ci.yml`        | Hosted Rust, Markdown, and basic repository gate.                                                                                                                                      |
| `.github/workflows/design.yml`    | Independent design-contract validation lane.                                                                                                                                           |
| `.github/workflows/toolchain.yml` | Path-filtered provisioning and smoke run for the pinned tuple, its example policy, and the audit corpus.                                                                               |
| `.github/workflows/proofs.yml`    | Verus proofs and negative controls (`make verus`), path-filtered, plus a weekly run.                                                                                                   |
| `.github/dependabot.yml`          | Cargo and GitHub Actions dependency updates.                                                                                                                                           |
| `Cargo.toml`, `Cargo.lock`        | Package metadata, lint policy, and dependency lockfile.                                                                                                                                |
| `rust-toolchain.toml`             | Pinned Rust toolchain and required components.                                                                                                                                         |
| `Makefile`                        | Public contributor entry points.                                                                                                                                                       |
| `AGENTS.md`                       | Contributor and coding-agent instructions.                                                                                                                                             |
| `.markdownlint-cli2.jsonc`        | Markdown lint policy.                                                                                                                                                                  |
| `.rustfmt.toml`, `clippy.toml`    | Rust formatting and lint policy.                                                                                                                                                       |
| `README.md`, `LICENSE`            | Project introduction and ISC licence.                                                                                                                                                  |

_Table 1: Repository paths and their responsibilities._

## Optional SMT experiment

The entry point `validation/smt_spike.py` coordinates these modules under
`validation/smt/`.

- `model.py` enumerates the domain and rechecks concrete requests.
  `checks.py` defines `Experiment` and validates results with `control` and
  `compare`. The comparison relies on these checks and the design harness.
- `queries.py` encodes goals for the `SolverAPI` protocol in `adapter.py`.
  Treat both the encoding and solver results as untrusted search aids.
- `timing.py` measures search with `measure_batch`. In `observation.py`,
  `observe_batch` records separate runtime observations through `Opa`. Neither
  timings nor observations settle a claim.
- `Spike.lean` contains trusted fixture definitions and fixed proofs. Solver
  output never enters Lean. In `replay.py`, `Tools` configures the compiler and
  audit worker for `measure`. The experiment trusts the local tools and report
  comparison. It issues no production evidence.

## Ownership boundaries

Keep implementation under `src/` until a working vertical slice creates a real
need for multiple crates. Keep Lean semantics and theorems under `lean/`; Rust
must not silently redefine them. Keep source-facing syntax and machine-readable
contracts under `contracts/` and `examples/`, rather than embedding fixtures in
tests or documentation.

`lean/` is repository-owned. Its `lakefile.toml`, `lean-toolchain`, and
`lake-manifest.json` are reviewed like any other source, and a change to them
is a toolchain-tuple change that needs the evidence ADR-003 describes. The
earlier prohibition on Lake configuration applies to _submitted_ configuration:
a policy author's Lake file, package, or compiled proof module is never
verifier input, and the worker checks generated data against the trusted
package in an isolated job directory instead.

`toolchain-pins.json` is the single authority for the upstream identity of the
provisioned artefacts; `scripts/provision_tools.py` reads it, verifies each
download against it, and installs under `.polean/tools/<name>/<sha256>/`. Do
not repeat those digests in prose, where they would become a second authority
and drift. `tests/toolchain/` observes the same pins at run time. OPA and Lean
live behind `#[ignore]`, because they need `make tools`; the Regorus
observations run everywhere.

The Python validation harness owns design-fixture consistency only. It must not
claim proof discharge, Rego semantic equivalence, or production runtime
correctness. Its properties are stated in the shape of the model obligations so
a false statement is caught early, but a passing search is sampling rather than
kernel-checked quantification, and it cannot stand in for the Lean development.
The Rust frontend and Lean package exist; their checks belong in separate lanes
with distinct result language.

`verus/` and `tools/` support the recognizer, settlement, capture, and
canonical-encoding proofs; the admission recognizer proof verifies production
admission's kernel and span wrapper. They are not part of the E0 toolchain
tuple in `toolchain-pins.json`, the installed release under `.verus/` is
untracked, and `make verus` is a proof check run by `proofs.yml` rather than a
commit gate. Roadmap 2.1.2 promoted the 1.2.2 admission spike into
`src/frontend/`, and `tests/admission/` remains its evidence and conformance
harness.

`tests/toolchain/boundary/` is the 1.2.4 execution-boundary probe, not the
product's supervisor. It is test-only, it starts real systemd scopes and
bubblewrap sandboxes only when `make boundary-probe` runs, and roadmap 4.3.1
promotes it. Its decision is recorded in
[ADR 0007](adrs/adr-0007-enforce-the-execution-boundary-with-a-user-scope-and-bubblewrap.md).

`examples/audit/` and the audit modules under `tests/toolchain/` are the 1.2.3
feasibility demonstration, not a production checker. The worker observes and
reports; `tests/toolchain/audit/settlement/` decides, and `verus/` proves what
that decision means. Nothing under `src/` is involved, and promotion is roadmap
2.2.4. The fixtures stay outside the Lake package, so compiling them writes
only to a scratch directory; the worker build is the one exception and writes
the ignored `lean/.lake/build`.

Update [documentation contents](contents.md) when adding, removing, or renaming
durable documents. Prefer Make targets for contributor entry points. Generated
build output, local virtual environments, editor state, proof caches, and
submitted evidence bundles remain untracked.
