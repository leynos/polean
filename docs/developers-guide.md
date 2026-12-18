# Developer guide

Polean currently consists of the first production Rust modules — bounded
ingestion and the closed policy IR — plus an executable design pack. Each
milestone must preserve the assurance distinctions in the technical design
rather than racing ahead to a broad Rego interpreter.

## Prerequisites

- Git;
- the Rust toolchain pinned by `rust-toolchain.toml`, with its
  `rustc-codegen-cranelift-preview` component;
- the `mold` linker on Linux (`.cargo/config.toml` selects it);
- `cargo-nextest`, which `make test` runs (`.config/nextest.toml` serialises
  the test that starts a child cargo and bounds each test's run time; see "Test
  timeouts and a contended host" below);
- Python 3.11 or later for the design harness;
- `jsonschema` and `hypothesis` from `validation/requirements.txt` for design
  checks;
- `uv`, which `make interrogate` runs interrogate through, and so `make lint`
  and `make all` need too;
- `cargo-audit` for `make audit`, which is a periodic check rather than a
  commit gate; and
- for the toolchain targets only: Python 3.14 built with `zstd` support (so
  that `compression.zstd` imports), `pytest` from
  `scripts/requirements-test.txt`, network access for the first provisioning
  run, and about 3.7 GiB of disk under `.polean/tools`; and
- for the Verus targets only: network access on the first `make install-verus`
  run, `uv`, and the pinned release and solver under `.verus/`.

`make tools`, `make test-scripts`, and `make toolchain-smoke` need the 3.14
interpreter, because the tests import the script and it imports
`compression.zstd` at load time. Point them at one with
`make toolchain-smoke PYTHON=...`. If no 3.14 interpreter with `pytest` is
installed,
`uv run --python 3.14 --with pytest==9.1.1 python -m pytest scripts/tests` runs
the same suite in an ephemeral environment and leaves no `uv.lock` or `.venv`
behind. `make interrogate` asks `uv` for 3.14 as well
(`uv tool run --python 3.14`), so `make lint` fetches an interpreter on a host
that has none. `cargo-insta` is needed only to review a changed Regorus AST
snapshot.

Hosted CI installs Markdown tooling separately. Local contributors may install
`mdtablefix` 0.6.1 or later and `markdownlint-cli2` to reproduce every
formatting and prose gate.

## Common commands

`make help` lists every target with its one-line description. The contributor
targets are:

| Target                   | Effect                                                                |
| ------------------------ | --------------------------------------------------------------------- |
| `make build`             | Build every Rust target and feature.                                  |
| `make check-fmt`         | Verify Rust formatting and Markdown table layout; changes nothing.    |
| `make fmt`               | Rewrite Rust formatting and Markdown tables in place.                 |
| `make typecheck`         | Type-check every Rust target with warnings denied.                    |
| `make interrogate`       | Require a docstring on every Python definition (100 per cent).        |
| `make lint`              | Check docstrings, build documentation, run Clippy and Whitaker.       |
| `make lint-whitaker`     | Run the Whitaker Dylint suite through its wrapper, warnings denied.   |
| `make markdownlint`      | Lint Markdown with the repository configuration.                      |
| `make test`              | Run Rust unit, integration, and documentation tests.                  |
| `make test-warmup`       | Compile the admission guard's copy before a timed suite run.          |
| `make test-scripts`      | Test the provisioning script with pytest.                             |
| `make tools`             | Provision the digest-checked OPA and Lean artefacts.                  |
| `make toolchain-smoke`   | Provision, then run the ignored OPA, Lean, and audit observations.    |
| `make lean-semantics`    | Provision, then check the pinned Lean semantics and their controls.   |
| `make boundary-probe`    | Provision, then run the execution-boundary probes on one thread.      |
| `make install-verus`     | Install the pinned Verus release and Z3 solver locally.               |
| `make verus`             | Run every Verus proof entry point, its controls, and `--no-cheating`. |
| `make design-check`      | Validate schemas, policy fixtures, abstractions, and witnesses.       |
| `make design-properties` | Search the admitted input domain for model-side counterexamples.      |
| `make design-boundary`   | Test the harness's orchestration and storage boundaries.              |
| `make audit`             | Audit Rust dependencies for known vulnerabilities.                    |
| `make clean`             | Remove Rust and Python build artefacts.                               |
| `make all`               | Run every local commit gate in sequence.                              |

_Table 1: Contributor command targets._

`make lint-whitaker` runs `whitaker --all` over every target and feature. To
set it up locally, install `whitaker-installer` 0.2.11 or later (for example
with `cargo binstall whitaker-installer`) and run
`whitaker-installer --cranelift` once. The flag also installs
`rustc-codegen-cranelift` for Whitaker's own toolchain. The
`make lint-whitaker` route selects LLVM for the development profile, so the
suite itself does not need the component; it stays so that a bare `cargo`
command under that toolchain can build if a Cranelift opt-in (the repository
default is LLVM) is enabled. The repository's `rust-toolchain.toml` component
does not cover it. The installer installs the lint libraries and writes the
`whitaker` and `whitaker-ls` wrappers to `~/.local/bin` (or `$XDG_BIN_HOME`);
add that directory to `PATH`. Run lints through the `whitaker` wrapper, which
points Dylint at Whitaker's verified Clippy snapshot; bare `cargo dylint` is
unsupported. The first run builds the Dylint driver once. Whitaker's driver
uses its own pinned toolchain, so it coexists with the repository's.

Cognitive complexity is not gated by Clippy. Clippy's `cognitive_complexity`
scores code after macro expansion, so it counts branching a macro generated,
and neither `Cargo.toml` nor `clippy.toml` enables it. Whitaker's experimental
`macro_aware_cognitive_complexity` gates it at `max_complexity = 9`,
CodeScene's ceiling. `dylint.toml` opts in with
`[whitaker] experimental = ["macro_aware_cognitive_complexity"]`. Fix a finding
by extracting named helpers, never by raising the threshold. A Whitaker suite
installed before the lint existed (v0.2.12 or earlier) does not register it and
silently leaves the gate inactive, so rerun `whitaker-installer --cranelift` to
refresh the suite after updating a checkout.

Test code reaches the filesystem through `cap-std`: the toolchain tests share
the ambient-authority helpers in `tests/toolchain/ambient.rs`, because
Whitaker's `no_std_fs_operations` lint rejects `std::fs`.

The usual loop is `make check-fmt`, `make typecheck`, `make lint`, `make test`,
`make test-scripts`, `make design-check`, `make design-properties`, and
`make design-boundary`, plus `make toolchain-smoke` when the toolchain tuple is
in scope. `make all` runs the commit gates, but run them individually while
iterating, so a failure is attributable to one gate. Do not run these
concurrently: the build cache serializes better sequentially, and concurrent
gate runs interleave their output. `make verus` is a proof check, not part of
that loop or of `make all`; run it when the recognizer kernel, the settlement
decision, the capture kernel, the canonical encoder, the tenant-write semantics
companion, or any proof's specification or lemmas change. It scans every proof
tree for forbidden constructs, runs every entry point, and then replays the
registered negative controls. CI runs it through `.github/workflows/proofs.yml`
on GitHub-hosted runners, installing Verus and Z3 only through the shared
`install-prover-tools` action, on pull requests and pushes that touch the
proofs and weekly.

`make lean-semantics` depends on `make tools` too. It first counts the
selection with `cargo test --ignored --list smoke::semantics::` and fails when
fewer than eight tests are selected, because a filtered `cargo test` that
matches nothing exits zero and would report success with no work done. It then
copies the trusted Lean package into a fresh directory under `target/`, builds
the `Polean` target, and compiles the fixed checks with the pinned `lean`,
accepting a check only when it exits zero and writes nothing. It is the primary
evidence for the tenant-write semantics; see
[ADR 0010](adrs/adr-0010-lean-and-verus-tenant-write-semantics.md). A green
`make verus` does not repair a red `make lean-semantics` and vice versa: the
two developments are separate specifications.

`make toolchain-smoke` depends on `make tools`, so one command covers
provisioning. The first run downloads 628 MiB; later runs verify whatever is
already installed and use no network. `.polean/tools/` is untracked, and
`rm -rf .polean/tools` is always safe.

`make test` also observes the pinned Regorus, because that needs no
provisioning: it parses the baseline source, snapshots the AST JSON, and
evaluates four requests. `make toolchain-smoke` adds the provisioned OPA and
Lean observations, including the audit corpus. OPA agreeing with Regorus on
four requests is not conformance evidence; see the assurance boundary in
[the technical design](technical-design.md).

`make test-scripts` and `make toolchain-smoke` need the Python 3.14 interpreter
described above. The `toolchain` workflow runs both on every pull request that
touches a pin, the script, the Lean package, the smoke tests, the example
policy they evaluate, the manifests, the `Makefile`, or the workflow itself, so
an unavailable local interpreter does not leave the provisioning path
unobserved.

`make design-check` may rewrite the committed validation summary and witness
files after verifying them. Review those changes rather than assuming any
regeneration is harmless. `make design-properties` only reads the repository
and writes nothing.

`make design-properties` needs `hypothesis`, which is not a system package.
Hosted CI installs `validation/requirements.txt` first. Locally, either install
that file into the active interpreter or point the target at one that already
has it: `make design-properties PYTHON=/path/to/python`.

`make audit` requires `cargo-audit` and reaches the network to fetch the
advisory database, so it is a periodic dependency check rather than part of
every commit. It is not in `make all` for that reason.

## The development build standard

`.cargo/config.toml` holds the estate's development build defaults, so a bare
`cargo build` gets them:

- the parallel `rustc` frontend (`-Zthreads=8`) in `[build] rustflags`;
- the `mold` linker, in a Linux-only target table. Cargo selects a single
  `rustflags` source rather than merging them, so the Linux table repeats
  `-Zthreads=8`; and
- LLVM as the `dev` profile default. The estate standard is LLVM, with review
  due 14 May 2027 under the
  [estate ADR](https://github.com/leynos/concordat/blob/main/docs/adrs/adr-0004-cranelift-is-not-part-of-the-rust-build-standard.md).
  The `[profile.dev] codegen-backend = "cranelift"` selection in
  `.cargo/config.toml` is commented out; uncommenting it is a persistent opt-in
  that also needs `scripts/tests/test_build_standard.py` updated. The
  `[unstable] codegen-backend` key and the component stay. Cranelift does not
  unwind, so no test may rely on a caught panic under it. The
  `[profile.dev.package.zmij]` override stays for that opt-in: `zmij`, the
  float formatter `serde_json` uses in its diagnostics, renders an `f64`
  through an SSE2 intrinsic that Cranelift does not lower
  (`llvm.x86.sse2.pmulhu.w`; rustc_codegen_cranelift#171).

Assigning `RUSTFLAGS` replaces every `rustflags` source, so the `typecheck`
recipe restates the flags through `STANDARD_RUSTFLAGS`. The Whitaker route
takes none of them: an `env` prefix on the Whitaker command clears the
inherited encoded flags and target settings, assigns `RUSTFLAGS` the warning
policy alone (unset, Cargo would still read the configuration's `rustflags`),
and sets `CARGO_PROFILE_DEV_CODEGEN_BACKEND=llvm` to displace any opted-in
Cranelift selection (with `CARGO_UNSTABLE_CODEGEN_BACKEND=true`, which opts in
the temporary Cargo project where Dylint builds its driver), so its
installer-managed toolchain builds without repository development flags.
`scripts/tests/test_build_standard.py` holds the other build-standard properties
(`make test-scripts`); the Concordat rule is the check for the Whitaker route.
CI installs `mold` through `install-mold` on `setup-rust`, and the Cranelift
component for the Whitaker toolchain through `cranelift: 'true'` on
`install-whitaker`, the CI equivalent of `whitaker-installer --cranelift`.

## Test timeouts and a contended host

`make test` runs `cargo nextest`, whose bounds live in `.config/nextest.toml`.
They form a hierarchy, each level strictly above the one it contains:

| Level                                      | Bound  |
| ------------------------------------------ | ------ |
| Per test, ordinary                         | 5 min  |
| Per test, nested build (timed pass)        | 30 min |
| Per test, nested build (`warmup`)          | 40 min |
| Whole run (`global-timeout`), each profile | 45 min |
| CI job (`timeout-minutes`)                 | 60 min |

Each level exceeds the level below it so a failure is reported by the narrowest
bound that applies, rather than by an outer job being cancelled with no
diagnostic. They are upper bounds, not expected durations: a passing run
finishes in whatever it takes and pays nothing for the headroom.

The wide allowance exists for one case. Exactly one test starts a child cargo,
`compile_fail::tests::the_protected_matches_stop_the_build_when_a_variant_is_unhandled`,
and it compiles the workspace three times through the same compile-admission
pool every other process on a shared host uses. When other agents' builds have
queued hundreds of compiler requests ahead of it, a cold build waits rather
than hangs; the test logs a `SLOW` line each minute so the wait is visible. The
ordinary allowance would fail such a run for queueing alone, which is why the
bound is generous.

That test is selected by name rather than by binary. Selecting
`binary(=admission)` would put all 76 tests in that binary into the serial
`nested-cargo-builds` group and onto the wide allowance, which slows the suite
and hides a genuinely slow ordinary test. If a second test starts a child
cargo, add it to the filter rather than widening the selection.

On a dedicated CI runner there is no compile-admission queue, so the bounds are
never approached; the job timeout stays above the suite's so nextest reports
first.

## Warming the nested build before the timed suite

An allowance only decides how long a queued build may take; it does not stop
the build queueing. `make test` therefore depends on `make test-warmup`, which
runs the one nested-build test once, immediately before the timed pass, under a
separate `warmup` nextest profile with a longer allowance:

```sh
make test-warmup   # or: make test, which runs it first
```

The guard copies the repository into the build's target directory and compiles
the copy three times. It makes that copy at a stable path,
`target/compile-fail/workspace`, because Cargo keys a package's artefacts by
its source path: a copy at a new path would recompile every dependency, and a
copy at the same path reuses the dependency graph the warm-up compiled, leaving
only the guard's own test crate to rebuild for each phase. This holds on a
contended host, where a cold build would otherwise wait in the
compile-admission queue inside the test's allowance, and in CI, where
`setup-rust` enables `sccache`, which also keys entries by source path.

The sources are recopied from the repository on every run, so a directory left
by an interrupted run cannot be mistaken for the current tree. One limit
follows from the stable path: the guard cannot run concurrently with itself in
one target directory. Nextest runs it once, in the serial `nested-cargo-builds`
group, and the Makefile runs the warm-up before the timed pass, so both
supported routes are sequential. A stress run
(`cargo nextest run --stress-count`) that repeats the test in parallel needs
`-j 1`.

A filtered `cargo nextest run` does not run the `test-warmup` prerequisite, so
run `make test-warmup` first when selecting that test alone; the 30-minute
per-test allowance remains the bound for a run that does not.

## Fetching dependencies before tests

The admission compile-fail test starts its own `cargo`. Cargo resolves
dependencies while it holds the package-cache lock in `$CARGO_HOME`, so a nested
`cargo` that resolves cold can wait on another repository's build for many
minutes. The fix is to fetch once, before any test starts, and to run the
nested call offline:

- `make test` runs `cargo fetch --locked` first. A failed fetch stops the run,
  and CI reaches it through `make test`.
- The admission test passes `--offline` and sets `CARGO_NET_OFFLINE=true`.

Prepare a direct or offline run with `cargo fetch --locked` first. The estate
lint rule `nested-cargo-offline-tests` checks both.

## Changing a toolchain pin

`toolchain-pins.json` is the authoritative identity of the provisioned
artefacts, and [ADR 0003](adrs/adr-0003-pin-the-e0-toolchain-tuple.md) is the
record of why the tuple is what it is. A pin change is a tuple change:

1. Edit `toolchain-pins.json` — the upstream URL, the SHA-256, and the byte
   size — or, for Regorus or Rust, `Cargo.toml` and `rust-toolchain.toml`. A
   Lean pin also carries `root`, the archive's extraction directory, and
   `identity`, the complete line `lean --version` must print; the smoke test
   compares that line character for character rather than checking a version
   prefix.
2. For a Lean pin, update `lean/lean-toolchain` so it still selects
   `leanprover/lean4:v<version>`. The smoke test requires that selection to
   match the pin exactly, so leaving it behind fails the run.
3. Run `make tools`, which must reject any artefact that does not match the new
   pin, then `make toolchain-smoke`.
4. If `lean` or `lake` changed, the pinned Lake regenerates
   `lean/lake-manifest.json`. Review the diff and commit it when the content
   changed; a rebuild that produces no content change needs no commit.
5. If a Regorus change alters the AST snapshot, review it with
   `cargo insta review` and accept only a difference with a documented cause.
6. For a Lean pin, review the audit corpus's pin-bound evidence: `PIN` in
   `tests/toolchain/audit/wire/mod.rs`, the canonical snapshots, and the
   foundation names. [The audit corpus](#the-audit-corpus-123) lists what each
   holds and why.
7. Update ADR-003 with the new tuple, its provenance, and the reason, and
   refresh any prose that repeats the version.

Never edit an installed file under `.polean/tools/` to make an observation
pass: the directory is digest-named and disposable, and the next run replaces
it.

## The production modules

The crate now holds the trusted frontend that roadmap 2.1.1 delivered, not a
scaffold. `src/lib.rs` still exports `STATUS` and `project_name()` so the
crate's identity survives, but no part of the library is a placeholder:

| Module           | What it owns                                                                                      |
| ---------------- | ------------------------------------------------------------------------------------------------- |
| `src/profile.rs` | The profile's constants: identifier, size caps, rule and atom bounds.                             |
| `src/bounded/`   | `read_bounded`, a size-capped reader over any `io::Read`.                                         |
| `src/source/`    | `PolicySource`: bounded, UTF-8-checked, NUL-free ingestion that preserves every kept byte.        |
| `src/ir/model/`  | The closed `Atom`, `Rule`, and `Policy` types and the canonical encoder, written inside `verus!`. |
| `src/ir/decode/` | The general and strict JSON decoders and their one-fault-per-input classification.                |

`source` is a deliberate departure from the design's `frontend` name: ingestion
is not the frontend, which is the Regorus adapter roadmap 2.1.2 owns.

### Re-use `bounded::read_bounded`

Any new reader of untrusted bytes must go through `bounded::read_bounded`
rather than reading to end and then checking a length. It reads at most one
byte past the allowance, so an over-size input is reported without buffering it
first. Roadmap 2.1.3's request decoder must use it, not write a second reader;
a second reader is a second place for the cap to be wrong.

### The `verus!` kernel pattern

`src/ir/model/` is ordinary production Rust that happens to sit inside
`verus!`. The same files are verified through `#[path]` from
`verus/policy_canonical.rs`, so there is no second copy of the encoder: a
change to the shipped code either keeps the proof true or breaks it. Under plain
`rustc`, `verus!` erases the ghost items, so the binary carries none of the
proof.

Three rules follow from that arrangement:

- Keep the model's modules as file modules (`mod.rs`, `tokens.rs`, `bytes.rs`,
  `interface.rs`), not inline `mod` blocks. Whitaker's
  `module_must_have_inner_docs` fires for an inline module inside `verus!` no
  matter how its `//!` is written, and an `#[expect]` cannot be hoisted out.
- Write byte constants in element form (`[b'[', b']']`). Clippy's
  `byte_char_slices` prefers `*b"[]"`, but Verus needs the element form to
  relate the array to a `Seq<u8>`; a scoped `#[expect]` with a reason is the
  resolution.
- A `pub open` specification cannot read a private field. Where a lemma needs
  one, provide a `pub closed` accessor and `reveal` it in the proof.

### Test placement

Unit tests live beside their module in `*_tests.rs` or a `tests` submodule;
integration tests live under `tests/`. `tests/ingestion/` is the roadmap 2.1.1
suite: contracts, fixtures, an error snapshot, property tests, and BDD
scenarios. Assertions that need structure use `googletest` matchers; equality
assertions use `pretty_assertions`; snapshots use `insta`.

Add a regression test at the boundary where a fault could recur. A new policy
atom or input distinction needs model semantics, abstraction analysis,
fixtures, claims or proof updates, and source-runtime conformance coverage.

### Registering a Verus proof

A new proof entry point needs all of:

1. a file under `verus/` whose `#[path]` reaches the production sources;
2. the file listed in `VERUS_PROOF_FILES` in the `Makefile`;
3. a `ProofTree` and at least one `Control` in
   `scripts/verus_control_catalogue.py`, so `make verus-controls` shows the
   proof rejects a mutated body or a weakened specification. Each `Control`
   declares the `obligation` function that must fail and may carry
   `extra_edits` for a co-bug control. The forbidden-construct scan lives in
   `scripts/verus_control_scanner.py`, staging, verifier invocation and
   rejection attribution live in `scripts/verus_control_runner.py`, and
   `scripts/check_verus_controls.py` is the thin command boundary that wires
   them together. Each tree's controls run in a disposable copy under `target/`
   that is removed when the tree finishes; the runner scans the staged copy of
   each tree before its baseline, so Verus checks the bytes the scanner
   accepted. A rejection counts only when every expected substring appears in
   one located `error:` block whose enclosing function is that obligation; the
   parsing and location lookup live in `scripts/verus_diagnostics.py`, and an
   unreadable staged source is reported as a read failure rather than a
   mismatch. The lookup blanks comments and literal contents before matching
   declarations, and each control is applied to the restored staged baseline
   rather than the live checkout;
4. the verified paths added to the `pull_request` and `push` path filters in
   `.github/workflows/proofs.yml`, or the job will not run when they change.

`make verus` runs the proofs and the controls, and then the supplementary
`verus-no-cheating` target, which reruns each proof file with Verus's
`--no-cheating` flag. That flag makes the verifier itself reject `assume`,
`admit`, `verifier::external_body` and similar constructs; the source scan
already forbids them, and the rerun corroborates that at the tool boundary. The
target is not part of `make all`.

## Admission spike

`tests/admission/` is the test-only spike from roadmap 1.2.2. It classifies a
committed corpus through a closed decode of the Regorus AST JSON, a profile
walk, and a canonical-token recognizer. Nothing under `src/` is involved, and
the spike decides nothing in production: 2.1.1 owns ingestion and IR types, and
2.1.2 owns production admission and diagnostics.

The spike's evidence is in three places:

- `examples/admission/` holds one `.rego` fixture per profile and excluded
  construct, plus generated sources for byte sequences a file cannot carry
  safely. The manifest `examples/admission/manifest.json` is JSON Lines; each
  entry names the fixture, the AST node kinds it adds, and the outcome the
  admission spike must reach. A committed fixture without an entry, or an entry
  without a fixture, fails the bijection test.
- `tests/admission/snapshots/` holds the reviewed observation of every fixture
  and the mutation counts. A diff means the frontend, the walk, or the corpus
  changed; review it with `cargo insta review` rather than accepting it.
- `docs/admission-feasibility-record.md` states the verdict per construct class
  and what the evidence does and does not establish. Update it, not only the
  tests, when a verdict changes.

Adding a fixture means adding its manifest entry and checking that the observed
node kinds are the ones the entry claims. Do not widen the grammar to make a
fixture pass: the profile is the specification, and the design check and the
record both depend on it staying fixed.

`make install-verus` installs the Verus release and Z3 solver pinned in
`tools/verus/`, digest-checked. `make verus` runs five proof entry points:
`verus/admission_recognizer.rs`, which compiles the recognizer kernel through
`#[path]`, `verus/audit_settlement.rs`, which compiles the settlement decision
through `#[path]`, `verus/boundary_capture.rs`, which compiles the execution
boundary's stream-capture kernel through `#[path]`, and
`verus/policy_canonical.rs`, which compiles the canonical IR encoder in
`src/ir/model/` through `#[path]`, and `verus/policy_semantics.rs`, the
tenant-write specification companion. Before running them it scans every proof
tree's Rust sources for forbidden constructs, and afterwards it replays the
thirty-two negative controls that `scripts/verus_control_catalogue.py` holds and
`scripts/check_verus_controls.py` wires into the runner. Each control requires
a non-zero Verus exit and the expected substrings, all appearing within one
`error:` block that names a source location, and the function enclosing that
location must be the control's declared `obligation`. Verus runs with
`--multiple-errors 20`, so one failing obligation cannot mask the next. A
control with a block lacking a location, a match split across blocks, or a
failure in another function is rejected. A passing control therefore shows that
its intended obligation rejected the edit for the expected reason; it still
does not show that the obligation's statement is the one the specification was
written to defend, and establishes no refinement between the Verus companion
and the Lean model. A co-bug control applies two edits together in one run, so
a defect that each arm would mask alone — both `unlocked` evaluator arms
flipped, say — is still exercised. `make verus` also runs `verus-no-cheating`,
which reruns each proof entry point with Verus's `--no-cheating` flag so the
verifier itself rejects `assume`, `admit`, `verifier::external_body` and
similar constructs; the source scan already forbids them, and the rerun
corroborates that at the tool boundary. It is on-demand: `make all` needs no
solver, network connection, or several gigabytes of disk for Verus, while the
separate proofs workflow runs the same target in CI. The recognizer proof
establishes the kernel's byte-level soundness for sources of any length; its
completeness result is stated only for a canonical-token predicate, a
sufficient condition rather than a characterization of every accepted input.
The settlement proof establishes what acceptance means for a report settlement
is given; it does not establish that the worker told the truth. The capture
proof establishes that the stream capture keeps at most the cap, keeps the
stream's first bytes, and trips exactly when the stream is longer. The
canonical-encoding proof establishes that `src/ir/model/`'s encoder returns
exactly `render`, that the encoding is injective over every atom sequence, and
that the document's byte vocabulary is fixed.

None of these proofs establishes that the AST walk maps Regorus faithfully,
that the renderer chooses the right tokens, or that Rego means what the model
means. The tenant-write companion likewise establishes only its own
specification's obligations and no correspondence with Lean or Rego. The
canonical-encoding proof in particular concerns canonical IR bytes only: it
does not establish Rego admission, translation, or runtime agreement. Those
remain tested or open as the record describes.

## The execution-boundary probe (1.2.4)

`tests/toolchain/boundary/` is the test-only probe from roadmap 1.2.4. It
answers whether the execution boundary technical design §11 requires can be
enforced: a job runs offline, inside memory and output limits, in private
storage, and cancellation kills and reaps every process it started. Nothing
under `src/` is involved, and roadmap 4.3.1 promotes the supervisor, kernels,
and launcher into the product.

`make boundary-probe` provisions the pinned tools, then runs every ignored test
whose path starts `boundary::probe::`, on one test thread. It needs bubblewrap
0.10.0 or later and a systemd user manager that delegates `memory` and `pids`;
pass `PYTHON=` if the provisioner needs the 3.14 interpreter, as
`make toolchain-smoke` does. A run takes about 45 s on the development host and
starts real scopes, so it is not part of `make all` or CI. A host that lacks a
required mechanism fails with an `Unavailable` verdict naming what is missing
rather than running without isolation.

The pieces:

- `capture/mod.rs` is the bounded stream kernel: `Capture::feed` is verified
  against one model step, and the whole-stream theorem over every finite chunk
  sequence is proved for the model and composed with the per-call contract by a
  manual argument. `outcome.rs` classifies a job and decides the fail-closed
  platform verdict. `launch/` builds and checks the systemd and bubblewrap
  argument vectors; `platform/` observes the five enforcement controls;
  `scope/` and `supervisor/` run a job and tear it down; `process.rs` bounds
  every control subprocess; `canary.rs` parses the canary's report.
- `hostile/` is the child the probes re-execute. One ignored test is the entry
  point, selected by the `polean-hostile=<behaviour>:<nonce>` argument token,
  so an accidental `--ignored` run of the whole binary starts nothing. Its
  behaviours are finite by design; every path they touch is supplied as an
  argument, and the escapee's grandchild sleeps for a bounded time.
- `probe/unconfined.rs` shows each hostile behaviour succeeding without
  bubblewrap; `probe/bubblewrap.rs` requires the selected boundary to stop it;
  `probe/tools.rs` runs pinned OPA and Lean; `probe/bdd.rs` binds
  `tests/features/execution_boundary.feature`.
- `docs/adrs/adr-0007-enforce-the-execution-boundary-with-a-user-scope-and-bubblewrap.md`
  records the decision, the observed property matrix, the alternatives, and the
  residual trust.

Read a run's property matrix beside the feature file: each selected-boundary
probe has a negative control that must show the hostile behaviour succeeding,
and the canary's read-back is what turns "systemd accepted the properties" into
"systemd applied them". Adding a hostile behaviour means adding its module, its
target tokens, a selected-boundary probe, its negative control, and its feature
scenario; keep its size finite and its paths supplied by the probe. The
supervisor, kernels, and launcher are written to be promoted by 4.3.1, and the
probes are its acceptance suite; nothing in them is 1.2.4-specific except the
test-only names.

## The policy-semantics harness (2.2.1)

`tests/toolchain/semantics/` and `tests/toolchain/smoke/semantics/` are the
test-only harness for the pinned Lean tenant-write semantics. They observe the
fixed checks and negative fixtures in `examples/semantics/lean/`; they are not
a production evaluator, a public command, or a reusable runtime library,
nothing under `src/` imports them, and nothing is re-exported from `src/`.

The pieces:

- `semantics/mod.rs` is the private boundary. It owns the observation, bounded
  runner, report, package, controls and staging modules, and shares them
  between the ordinary unit and property tests and the provisioned real-tool
  runner without compatibility aliases.
- `semantics/bounded.rs` runs one child under a deadline with both pipes
  drained on their own threads, a per-stream cap of 1 MiB, and a process group
  of the child's own. The deadline is measured through an injectable monotonic
  clock: `run` supplies the system clock, the real-process tests deliberately
  measure elapsed wall time with it because they observe process-group and pipe
  scheduling, and a stepping clock gives deterministic deadline coverage. A
  child that exceeds the cap or overruns the deadline is stopped by signalling
  the whole group with `/bin/kill` and a negative pseudo-PID, so neither a
  grandchild holding a pipe open nor a post-cap process survives the run. The
  runner waits for both the child's exit and its readers; it is not a general
  supervisor.
- `semantics/observation.rs` is the silent-success contract: a check is accepted
  only when it exited zero and wrote nothing to standard output or standard
  error. `Rejection` distinguishes a failed exit, non-empty stdout, non-empty
  stderr and a capped stream that overflowed, and `report.rs` keeps compilation
  classification apart from the absence-note text in diagnostics while checking
  both the contract and the required `.olean` artefact. The observation tests
  include three proptest properties over generated byte vectors. Each runs 256
  cases from a fixed ChaCha seed, writes shrinking failures to
  `tests/proptest-regressions/semantics/observation.txt`, and logs the
  effective case count, algorithm, seed and regression path to standard output
  before running so an evidence log names the configuration used. The tests for
  `observation`, `report` and `staging` live in `#[cfg(test)]` modules in those
  files; `controls_tests.rs` exercises the control matcher against synthetic
  diagnostics.
- `semantics/package.rs` copies only the trusted package sources and fixed
  checks into a fresh directory under `target/polean-semantics/`, never an
  existing `.lake` tree, builds the explicit `Polean` target, and compiles the
  fixed checks with the absolute pinned `lean`. `semantics/staging.rs` applies
  one exact anchored edit to that disposable copy and fails closed when an
  anchor is absent or ambiguous.
- `semantics/controls.rs` names the negative controls (`HEAD_DROPPED`,
  `UNLOCKED_COBUG`, `EMPTY_POLICY_ALLOWS`, `WEAKENED_ROOT`, `ADMITTED_PROOF`,
  `NATIVE_COMPUTATION`), each of which must make the checks fail for its own
  declared reason rather than for a timeout, missing tool or unrelated error.
  Each control declares the `source` its failing diagnostic must locate and
  every substring that diagnostic must contain; a control is credited only when
  one error record both carries that location and holds all of them, so a
  matching message elsewhere or a warning in the right file does not count.
  `controls_tests.rs` exercises that matcher against synthetic diagnostics.
- `smoke/semantics/mod.rs` is the real-tool lane selected by
  `make lean-semantics` and by `make toolchain-smoke`'s `smoke::` filter;
  `smoke/semantics/bdd.rs` binds `tests/features/policy_semantics.feature`.
  Each real-tool test builds its own package copy: the behavioural scenarios
  receive the clean report through an explicit `rstest` fixture rather than a
  process-global cache, and each negative fixture builds its own disposable
  copy.

A green harness is evidence about this build of the library, the pinned kernel
and the fixed fixtures. It is not evidence about Rego, a policy runtime,
attribute authenticity or a source-to-model correspondence; see
[ADR 0010](adrs/adr-0010-lean-and-verus-tenant-write-semantics.md).

## The audit corpus (1.2.3)

`tests/toolchain/audit/` and `tests/toolchain/smoke/audit/` are the 1.2.3
feasibility demonstration. They show that a Lean worker can observe a
declaration's type and transitive axioms, and that Rust can decide acceptance
from that observation. They do not make the worker trustworthy, and nothing
under `src/` is involved: 2.2.4 owns promotion.

The pieces:

- `lean/PoleanAudit.lean` is the worker, built as the `polean-audit` executable
  by `lean/lakefile.toml`. It replays the requested non-toolchain modules over
  a base of the toolchain's `Init` plus the toolchain modules those imports
  directly use, collects axioms with `Lean.collectAxioms`, and prints one
  compact JSON report. It never sees the expected statement and emits no
  verdict. Making that base fixed, and classifying each module by where it
  resolved, is roadmap 4.3.2.
- `contracts/audit-request.schema.json` and `contracts/audit-report.schema.json`
  are the wire contracts. `tests/toolchain/audit/wire/` decodes them strictly:
  unknown and duplicate fields, missing nullable keys, out-of-range values, and
  trees over 4,096 nodes or depth 60 are refused before settlement sees them.
- `tests/toolchain/audit/settlement/decision/` is the acceptance authority.
  `verus/audit_settlement.rs` proves its obligations, and `make verus` runs it.
- `examples/audit/lean/AuditFixture/` holds the fixtures, and
  `examples/audit/manifest.json` is the hand-written expectation for each one.
  `examples/audit/sample-request.json` and `sample-report.json` show the wire
  shapes.
- `tests/toolchain/smoke/audit/` builds the worker, compiles the fixtures with
  the pinned Lean, runs the worker with a cleared environment, and compares
  each settlement with its manifest line.

### Reading a report

A report names the toolchain `githash`, the module, the replay result, and one
observation per requested root. `replay.status` is `accepted` or `rejected`; a
rejected replay carries a bounded `message` and no roots. Each root carries
`declaration`, which is `null` when the replayed environment has none, and
otherwise a `kind`, a `statement` tree, and the transitive `axioms`. A
`statement` of `null` means the type was outside the tree grammar or over
bound, which settlement treats as a mismatch rather than as agreement.

Settlement, not the report, decides. `accepted` means the report says the
kernel replayed the module, every requested root is a theorem of exactly the
expected statement, and every reported axiom is an approved foundation. That
conclusion depends on an accurate and complete worker report; settlement does
not verify the report itself. `rejected` carries findings naming the root and,
for an axiom, its position, except that a rejected replay yields one
`KernelRejected` finding with no root or item. `tool_failure` means the report
did not answer the request at all.

### Adding a fixture

1. Add the module under `examples/audit/lean/AuditFixture/`, importing only
   what it needs.
2. Add its line to `examples/audit/manifest.json`, naming the settlement and
   the exact findings in order.
3. Add the same line to `AUDIT_CORPUS` in `validation/audit_contracts.py`. That
   tuple is the reviewed authority the manifest is checked against, so editing
   the manifest alone fails `make design-check`.
4. Add its request to `tests/toolchain/smoke/audit/requests.rs`, building the
   expected statement from Lean's term encoding rather than copying it from a
   report.
5. Add the module to `FIXTURES` in `tests/toolchain/smoke/audit/corpus.rs`,
   dependencies first.
6. Run `make toolchain-smoke` and review the canonical snapshot diff with
   `cargo insta review` rather than accepting it unread.
7. Run `make design-check`.

Do not widen the grammar or the bounds to make a fixture pass. A new policy
atom or input distinction needs model semantics, abstraction analysis,
fixtures, claims or proof updates, and source-runtime conformance coverage.

### Pin-change evidence

A Lean pin change moves five things that the audit corpus holds fixed:

- `PIN` in `tests/toolchain/audit/wire/mod.rs` is the pinned githash. The
  decoder accepts any non-empty `githash`; settlement reports
  `ToolchainMismatch` as a tool failure when it differs from the supplied pin.
- `githash` in `examples/audit/sample-report.json` must equal `PIN`.
  `decode_report_accepts_the_shared_sample` compares them, so changing only
  `PIN` fails `make test`.
- The canonical snapshots under `tests/toolchain/smoke/audit/snapshots/` pin
  the report shape with `githash` redacted to `<pinned>`, so a pin bump does
  not churn them. Settlement separately compares the worker's `githash` with
  `PIN`, so the pin is checked at the settlement boundary rather than by a
  snapshot. Review any other diff with `cargo insta review`.
- The foundation names in `tests/toolchain/smoke/audit/requests.rs` and the
  settlement's literal keys are the pinned axioms. A toolchain that renames or
  adds one changes what acceptance means.
- The worker uses `Lean.collectAxioms`, `Environment.replay`, and `findOLean`.
  A Lean release that changes those APIs fails the worker build, which is the
  intended signal rather than a reason to pin an older API.

The Verus control anchors in `scripts/verus_control_catalogue.py` name exact
source text in the settlement and recognizer proofs. Moving that code without
updating the anchor fails `make test-scripts`, so a control cannot become a
silent no-op.

## Planned CLI configuration boundary

The CLI does not exist yet. Roadmap 2.1.4 introduces the application edge and
its `ortho_config` v0.10.0 integration; roadmap 4.2.2 extends it to `prove`.
The application owns Clap DTOs, configuration sources, and exit mapping, and
passes validated settings to domain libraries. Keep the dependency and its Rust
1.89.0 floor in the application rather than raising reusable libraries'
minimums. Keep default features enabled: v0.10.0 does not build with them all
disabled
([upstream issue 627](https://github.com/leynos/ortho-config/issues/627)). See
[ADR 0004](adrs/adr-0004-cli-configuration.md) and
[technical design §8](technical-design.md#8-cli-outcomes-and-failure-semantics).

Exercise source precedence with `MapEnv`, explicit file sources, and
`_with_sources` entry points; do not mutate the process environment in tests.
Use isolated child processes for CLI streams, statuses, and help. Test optional
missing files, unreadable or malformed files, unknown keys, and invalid values.
Verify that `verify` never discovers configuration and regenerates identical
output under conflicting files and environment. Do not treat conformance tests
as proof of source translation or runtime refinement.

## The validation harness

`validation/validate_design.py` checks the design fixtures. It separates
reading from publishing, so the checks receive reviewed documents as data
through `Repository` rather than reaching for a path of their own. This is
architectural separation, not enforced filesystem isolation: Python does not
prevent a check from opening a file, and only the checks' signatures and the
boundary tests give evidence that they do not.

- `Repository` is the read-only input boundary. Every method either returns a
  value or raises `HarnessIOError` naming the document, and every path is built
  from a repository-relative name, so a check names a document rather than
  holding a path of its own.
- `Workspace` subclasses `Repository` and is the sole publication boundary,
  adding `write_json` and `remove`. It is a parameter of `run_checks` and
  `main`, so the capability to change the tree appears in the signature rather
  than being implied by a module constant.
- `Fixtures` and `PolicyReview` are in-memory review data. `Fixtures.load()`
  reads every reviewed document once, and `validate_policies()` consumes that
  data and returns the counterexamples it found without writing anything.
- `run_checks()` is the composition root; `publish_witnesses()` persists a
  review's witnesses into the supplied workspace and replays them from there.
- `HarnessIOError` is the single shape for a read or write failure, and a
  document that fails its JSON Schema is reported as one named diagnostic. A
  run that fails a check before publication writes nothing; a failure inside
  publication can leave the witnesses it had already written, but never
  `design-validation.json`.

The audit wire contracts, their samples, and the hand-written corpus manifest
are checked in `validation/audit_contracts.py`, which `run_checks()` calls
once. The diagnostics it shares with the rest of the harness — `require`,
`check_schema`, and the negative-control message — live in
`validation/harness.py`, so neither module imports the other's orchestration.
The split keeps each file's subject visible; it does not change what any check
establishes.

`validation/property_fixtures.py` states the same model-side obligations as
Hypothesis properties. It requires one explicit `load_admitted()` call, made by
`main`, and passes the result to `Suite`, so a property reads `self.admitted`
rather than module state. Importing the module reads no profile or schema
document, though it does execute the sibling harness to reuse its definitions.

The negative controls in `validate_design.py` use the committed witness set,
including `witnesses/deny-all.json`, as their accepted members, so those files
must exist before a run. A checkout without them fails the run with a named
diagnostic rather than regenerating them: publication happens after the
controls, so it cannot rescue a missing witness.

`validation/test_boundary.py` tests that orchestration and storage boundary
rather than the fixtures, and `make design-boundary` runs it in the design
workflow alongside the other two. It snapshots the witness JSON files and the
summary document — not the whole tree — to observe both storage seams directly,
and calls the real entry points with deliberately altered inputs, which is what
catches a `validate_policies` that returned a constant review.

## Change discipline

Keep functional changes and assurance-claim changes explicit. A parser feature,
new atom, wider input domain, changed failure outcome, or revised trust
boundary must update the relevant contracts and design text before
implementation is reported complete.

Do not add a Rego form merely because Regorus can parse it. Admission requires
a specified model, source mapping, proof strategy, conformance fixtures, and
failure semantics. Unknown syntax fails closed.

Do not accept submitted Lean, Lake, native-library, or compiled proof artefacts
as executable input. The proposed verifier regenerates fixed modules from
admitted data in a pinned environment.

## Tests

Add the smallest test at the boundary where a defect could recur:

- Rust unit and integration tests for orchestration and contracts;
- design-fixture validation for schema and example consistency;
- Lean theorems for semantic, abstraction, checker-soundness, and witness
  claims;
- OPA and Regorus replay tests for observed source behaviour; and
- hostile-input tests for evidence binding and process supervision.

Passing one class of test does not upgrade another assurance dimension. In
particular, differential testing is not a source-to-model proof.

### Documented examples

The style guide requires a marker comment on the line immediately before every
executable fenced example in a user-facing document, and a loader that fails
the build on an unmarked fence, an unterminated fence, a missing identifier, or
a duplicate identifier. `tests/documentation_examples/mod.rs` is that loader,
ported from the reference implementation in `leynos/netsuke`; it is applied to
`README.md` and `docs/users-guide.md` by
`tests/documentation_examples_tests.rs`. Name each marker after the surrounding
section rather than a positional counter, so reordering a document does not
renumber unrelated markers. Indented fences count, so an example inside a list
item is contracted too. Both `CommonMark` fence characters count as well: a
tilde fence needs a marker exactly as a backtick fence does, and each closes
only on a run of its own character. A closing run may be longer than its opener
and may carry trailing spaces or tabs. The loader reads from column zero, so it
measures indentation relative to the file rather than to a containing list or
block quote; an example nested deeper than three spaces therefore escapes the
check instead of failing it. Keep examples top level or indented within that
limit.

The loader places no upper bound on a fence run, so runs longer than any the
sweeps enumerate are accepted. The sweeps in
`tests/documentation_examples/sweep.rs` are bounded regression coverage over
the dimensions the rules turn on — both fence characters, closers equal to and
longer than their opener, opening and closing indentation varied independently
within the supported range, and body and identifier variants — and they are not
a proof about arbitrary input. Describe their coverage by its stated bounds
rather than as exhaustive.

The loader enforces the marker contract only. It returns the fenced text; it
does not execute it, so a passing run is evidence about markers and not about
whether the documented commands succeed.

Because the style guide asks for each example to be executable and exercised,
the repository records the exception instead of leaving it implicit. The
`ExecutionScope` table in `tests/documentation_examples/scope.rs` classifies
every contracted example, and the corpus tests hold that table to the
repository rather than to a comment:

- A `Gate` fence must name only targets the `Makefile` declares. This checks the
  `make` invocations, not any surrounding environment preparation, which the
  workflows perform in their own steps; the `make test` fence in the
  [README](../README.md) also re-enters the gate that loads it, which is why
  the loader classifies rather than executes.
- A `DeferredUnimplemented` fence must still have nothing to run. Today that is
  the `polean` commands in the [user guide](users-guide.md), whose interface
  has no binary target. The test reads `Cargo.toml` and fails once a `[[bin]]`
  is declared, so declaring the binary forces the example to be reclassified
  rather than leaving a stale exemption behind.
- Adding an example without recording its scope fails, and a scope left behind
  after its example is removed fails too.

Treat execution as a separate obligation, and do not describe an example as
tested until something runs it.

### Toolchain observations

These observations follow the conventions below.

- One integration binary, `tests/toolchain/main.rs`, holds every module. A
  separate binary per module would link Regorus more than once, and a module
  used by only one target would be reported as dead code under the denied
  `allow` lint.
- `engine.rs` holds the runtime configuration and the entry point that both the
  structural observations and the BDD decisions use, so neither can observe a
  differently configured Regorus. `json.rs` holds the AST accessors.
- Observations return `Result<(), String>`, and helpers do too, so a failure
  names what was expected, what was found, and which source produced it. Avoid
  panics except where a test's own assertion is the observation.
- The Regorus AST snapshot is committed and reviewed. A diff is a change in
  what the frontend exposes, so review it rather than accepting it.
- Provisioned observations carry `#[ignore]` with the reason, and fail with a
  remediation message when the tool is absent. A silently skipped provisioned
  test would read as a pass.
- A missing tool is not a skip. `make toolchain-smoke` runs the ignored module
  by name, so an absent binary is a failure.
- The presence check itself is covered without provisioning, in
  `support/tests.rs` and `smoke/tests.rs`. They drive `path_exists` and
  `require_executable` through an explicit `Path`, so `make test` exercises the
  "install is unreadable" branch on any Linux host. `smoke` and `support` stay
  under the module line budget because their test children are separate files.
  Both are `mod.rs` directories, because the denied
  `clippy::self_named_module_files` lint forbids the `smoke.rs` plus `smoke/`
  sibling idiom.

## Documentation

Start with [documentation contents](contents.md). Update the terms of reference
when the problem, scope, users, or acceptance criteria change. Update the
technical design when implementation or assurance mechanisms change. Record
substantive, durable choices as ADRs.

ADRs live in `docs/adrs/` and are named `adr-nnnn-title-slug.md`, where `nnnn`
is a four-digit, zero-padded serial number and `title-slug` is a kebab-case
American Standard Code for Information Interchange (ASCII) rendering of the
title. Proposals that need review before acceptance live in `docs/rfcs/` and
follow the same pattern with an `rfc-` prefix. Number each series sequentially,
never renumber a published record, and update every inbound link when a record
is renamed. The [documentation style guide](documentation-style-guide.md)
specifies the required sections and templates.

## Toolchain updates

`rust-toolchain.toml` pins `nightly-2026-08-27`. Dependabot's `rust-toolchain`
entry in `.github/dependabot.yml` (directory `/`, weekly on Thursday at 09:00 in
`Etc/UTC`, the `dependencies` and `rust-toolchain` labels, one
`minor-and-patch` catch-all group) opens a pull request when a newer toolchain
exists. Review it like any other change: CI builds and tests the project on the
new toolchain. Dated nightly versions carry no SemVer meaning, so whether
Dependabot groups a bump or opens it alone depends on how it classifies the
version; both are normal. The entry sets no cooldown: a cooldown would filter
out the same-day Thursday nightly, and the weekly schedule already does that
job.

## YAML lint

`make lint` runs `make yamllint` and `make actionlint` as prerequisites.
`make yamllint` runs `yamllint --strict` over every tracked `.yml` and `.yaml`
file, reading `.yamllint.yml`, which extends the estate base
`.yamllint-estate.yml` (a verbatim copy of the concordat canon; do not edit
it). The base ignores Helm chart templates (`**/charts/**/templates/`), so a
tracked file there is passed to yamllint but not checked, and a local `ignore`
in `.yamllint.yml` replaces that entry rather than adding to it. Run it from
the repository root, because yamllint resolves `extends` against the current
directory. `make actionlint` checks the GitHub Actions workflows, accepting the
runner labels in `.github/actionlint.yaml`, and runs ShellCheck over their Bash
and `sh` `run:` scripts when it is on `PATH` (it skips PowerShell steps).

Install the tools locally at the versions CI uses:
`uv tool install yamllint==1.38.0`, and the `actionlint` 1.7.12 and
`shellcheck` 0.11.0 release binaries (a package manager's builds can differ and
change what the lint reports). CI installs the same pinned versions with the
`install-yaml-lint` action of `leynos/shared-actions` before it runs
`make lint`. The `YAMLLINT` and `ACTIONLINT` variables name the commands when
they are not on `PATH`.
