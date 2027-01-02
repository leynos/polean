# Assistant instructions

## Orientation

Start with [documentation contents](docs/contents.md), the
[terms of reference](docs/terms-of-reference.md), the
[technical design](docs/technical-design.md), and the
[repository layout](docs/repository-layout.md).

The repository contains production admission for the `polean.tenant-write.v0`
profile — bounded ingestion, the closed policy IR, the closed AST decoder, the
profile walk, and the verified canonical-token recognizer with a diagnostic
source map — but it is not yet a working policy checker. Do not describe
proposed commands, Lean theorems, OPA replay, source translation, or evidence
verification as implemented; admission establishes profile membership only
(claim 1).

## Assurance discipline

Keep these claims separate in code, tests, diagnostics, and documentation:

1. a source policy belongs to an admitted profile;
2. the Polean model satisfies a registered requirement;
3. source-to-model translation corresponds to the submitted Rego; and
4. OPA or another runtime corresponds to the model.

A passing differential test does not prove translation. A checked model theorem
does not authenticate request attributes or certify an application integration.
Unsupported syntax fails closed.

Do not accept arbitrary user Lean, Lake files, compiled proof modules, native
libraries, or plug-ins as verifier input. Generated proof jobs must contain
data inside fixed trusted templates.

## Code and documentation

Write clear, small functions with precise names. Comment assumptions and
trade-offs rather than narrating syntax. Use British English with Oxford
spelling in prose. Keep Rust modules under 400 lines and ordinary functions
under 70 lines unless a documented reason justifies an exception. A file
vendored byte for byte from an upstream, such as `scripts/uv_gate.py`, is
exempt, because splitting it would break its canonical digest.

Every Rust module begins with a module-level Rustdoc comment. Document public
items and include useful examples. Avoid `unsafe`; if it becomes unavoidable,
record the boundary and rationale before implementation.

Update durable documentation and machine-readable contracts whenever behaviour,
assumptions, profile syntax, claims, failure outcomes, or trust boundaries
change. Add or update an ADR for substantive architectural decisions.

## Quality gates

Run the relevant subset of:

```bash
make check-fmt
make typecheck
make lint
make lint-whitaker
make test
make test-scripts
make toolchain-smoke
make boundary-probe
make design-check
make markdownlint
```

`make lint` first runs `make interrogate`, which needs `uv` and fails on any
Python definition under `INTERROGATE_TARGETS` (`scripts` and `validation`)
without a docstring, and on any `MISSED` row, since the percentage is rounded.
Add a new Python directory to that list.

`make lint` already runs `make lint-whitaker`, the Whitaker Dylint suite. Run
it through the `whitaker` wrapper, never bare `cargo dylint`. Its first run on
a machine builds the Dylint driver and needs the network.

`make toolchain-smoke` needs Python 3.14 with `compression.zstd`, and the first
run needs network access; see the [developer guide](docs/developers-guide.md).
Run it when a change touches a pin, `scripts/`, `lean/`, or `tests/toolchain/`.

`make boundary-probe` starts real systemd scopes and bubblewrap sandboxes, so
it needs bubblewrap 0.10.0 or later and a systemd user manager that delegates
`memory` and `pids`. Run it when a change touches `tests/toolchain/boundary/`,
the execution-boundary feature file, or the supervisor's dependencies. It is
not part of `make all` or CI, because a host that lacks the prerequisites fails
closed rather than passing.

- **No cold compilation in tests.** A running test must never pay for a cold
  dependency build. If a test starts its own Cargo or compiler build (through
  `trybuild`, for example), a warm-up step must fill the target directory that
  build uses before the timed suite starts, with that build's own features,
  compiler flags, target and profile. Add the test to the repository's warm-up
  step, or create one if there is none. Do not raise a timeout, add a retry or
  rerun the suite to get past a cold build.
- **No online Cargo installations in tests.** Tests must not run `cargo install`
  or `cargo binstall` against a registry or any other network source, nor
  download tools or crates in any other way. Install the tools a test needs
  before the suite, at a pinned version, and run nested Cargo commands with
  `--offline` against dependencies that `cargo fetch --locked` has already
  fetched. Tests of installation logic must use a stand-in for the installer.

Add regression tests at the boundary where a fault could recur. A new policy
atom or input distinction requires model semantics, abstraction analysis,
fixtures, claims or proof updates, and source-runtime conformance coverage. Do
not widen the grammar merely to make a parser test pass.

Use imperative commit subjects and explain the reason and assurance impact in
the body. Keep refactoring separate from functional changes where practical.
