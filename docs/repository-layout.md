# Repository layout

Polean adopts the small Rust repository shape used by Combobulate pull request
1, then adds first-class directories for the Lean boundary, policy contracts,
example source, and design validation. Roadmap 2.1.1 delivered the first
production modules — bounded ingestion and the closed policy IR — and later
roadmap items add the frontend, model, evidence, and oracle modules the
technical design proposes.

## Paths and responsibilities

| Path                                 | Responsibility                                                                                                                                           |
| ------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `src/lib.rs`                         | Rust crate root: the module declarations and the crate identity.                                                                                         |
| `src/profile.rs`                     | Profile constants: identifier, source and document budgets, and rule and atom bounds.                                                                    |
| `src/bounded/`                       | `read_bounded`, the size-capped reader that ingestion and later request decoding share.                                                                  |
| `src/source/`                        | `PolicySource`: bounded, UTF-8-checked, NUL-free ingestion that preserves every kept byte.                                                               |
| `src/ir/model/`                      | The closed `Atom`, `Rule`, and `Policy` types and the canonical encoder, written inside `verus!`.                                                        |
| `src/ir/decode/`                     | The general and strict JSON decoders and their one-fault-per-input classification.                                                                       |
| `tests/`                             | Rust integration tests for implemented public behaviour, including the test-only 1.2.2 admission spike.                                                  |
| `tests/toolchain/`                   | Observations of the pinned Rust, Regorus, Lean, and OPA tuple, including the audit wire adapter, settlement, and end-to-end corpus.                      |
| `tests/toolchain/boundary/`          | The test-only 1.2.4 execution-boundary probe: capture kernel, supervisor, scope, launcher, platform check, and the hostile behaviours and probes.        |
| `tests/features/`                    | Behaviour specifications bound by `rstest-bdd`, including the execution boundary's.                                                                      |
| `tests/admission/`                   | The 1.2.2 admission spike: closed decoder, profile walk, recognizer, properties, feature scenarios, and a compile-fail guard for the exhaustive walks.   |
| `examples/admission/`                | Admission corpus fixtures and their JSON Lines manifest; separate from the tenant-write example.                                                         |
| `examples/audit/`                    | Audit corpus: Lean fixtures, their JSON Lines manifest, and sample request and report documents.                                                         |
| `examples/semantics/`                | Fixed Lean fixtures and checks for the tenant-write policy semantics; trusted development-check inputs, not public proof jobs.                           |
| `verus/`                             | Verification of the recognizer kernel, the audit settlement, the boundary capture, the canonical encoding, and the tenant-write specification companion. |
| `tools/`                             | Pins for the Verus release, the Z3 solver, and the prover launcher; development-only.                                                                    |
| `lean/`                              | Pinned Lean package: toolchain selection, Lake configuration, the smoke library, the `Polean` tenant-write semantics, and the audit worker.              |
| `contracts/`                         | Versioned profile, profile schema, request, policy, claims, result, CLI, and audit request and report contracts.                                         |
| `examples/tenant-write/`             | Baseline Rego source, policy IR fixtures (pretty-printed JSON, not canonical bytes), claims, requests, and mutations.                                    |
| `validation/`                        | Design-fixture checks, property checks, and witnesses; not the production checker.                                                                       |
| `scripts/`                           | Digest-checked toolchain provisioning, with its pytest suite in `scripts/tests/`.                                                                        |
| `scripts/check_verus_controls.py`    | Thin command boundary for `make verus-controls` that wires the catalogue, scanner, diagnostics and runner together and reports each control's evidence.  |
| `scripts/verus_control_catalogue.py` | Static catalogue of Verus proof trees and their controlled defect edits.                                                                                 |
| `scripts/verus_control_scanner.py`   | Forbidden-construct scan and comment/literal blanking for staged proof sources.                                                                          |
| `scripts/verus_control_runner.py`    | Stages each proof tree under `target/`, invokes the pinned Verus binary and attributes rejections to the declared obligation.                            |
| `scripts/verus_diagnostics.py`       | Parses Verus diagnostic records and resolves their source locations to the enclosing function.                                                           |
| `toolchain-pins.json`                | The authoritative upstream URL, digest, size, and version of each pinned artefact.                                                                       |
| `.polean/tools/`                     | Untracked, digest-named install root for the provisioned OPA binary and Lean archive.                                                                    |
| `.verus/`                            | Untracked install root for the pinned Verus release and Z3 solver.                                                                                       |
| `docs/`                              | Terms of reference, technical design, guides, vocabulary, and decisions.                                                                                 |
| `docs/contents.md`                   | Canonical documentation index.                                                                                                                           |
| `docs/adrs/`                         | Accepted architecture decision records, named `adr-nnnn-title-slug.md`.                                                                                  |
| `docs/rfcs/`                         | Reserved for proposed changes, named `rfc-nnnn-title-slug.md`; none are committed yet.                                                                   |
| `.github/workflows/ci.yml`           | Hosted Rust, Markdown, and basic repository gate.                                                                                                        |
| `.github/workflows/design.yml`       | Independent design-contract validation lane.                                                                                                             |
| `.github/workflows/toolchain.yml`    | Path-filtered provisioning and smoke run for the pinned tuple, its example policy, and the audit corpus.                                                 |
| `.github/workflows/proofs.yml`       | Verus proofs and negative controls (`make verus`), path-filtered, plus a weekly run.                                                                     |
| `.github/dependabot.yml`             | Cargo and GitHub Actions dependency updates.                                                                                                             |
| `Cargo.toml`, `Cargo.lock`           | Package metadata, lint policy, and dependency lockfile.                                                                                                  |
| `rust-toolchain.toml`                | Pinned Rust toolchain and required components.                                                                                                           |
| `Makefile`                           | Public contributor entry points.                                                                                                                         |
| `AGENTS.md`                          | Contributor and coding-agent instructions.                                                                                                               |
| `.markdownlint-cli2.jsonc`           | Markdown lint policy.                                                                                                                                    |
| `.rustfmt.toml`, `clippy.toml`       | Rust formatting and lint policy.                                                                                                                         |
| `README.md`, `LICENSE`               | Project introduction and ISC licence.                                                                                                                    |

_Table 1: Repository paths and their responsibilities._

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
Once the Rust frontend or Lean package exists, their checks belong in separate
lanes with distinct result language.

`verus/` and `tools/` support the recognizer and settlement proofs, not
production admission. They are not part of the E0 toolchain tuple in
`toolchain-pins.json`, the installed release under `.verus/` is untracked, and
`make verus` is a proof check run by `proofs.yml` rather than a commit gate.
The admission spike in `tests/admission/` is test-only: its IR is a throwaway
type. Roadmap 2.1.1 delivered production ingestion and the policy IR;
production admission remains roadmap 2.1.2 work.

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
