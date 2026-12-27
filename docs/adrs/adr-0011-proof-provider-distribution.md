# ADR 0011: qualify a system Lean provider and defer a standalone release

## Status

Proposed. This record authorizes no release, new evidence format, or kernel.

## Date

2026-12-26.

## Context and problem statement

[Issue 99](https://github.com/leynos/polean/issues/99) asked whether
maintainers and occasional users can share one assurance contract. Distribution
maintainers need to share dependencies. A first offline evaluation needs all
proof resources available at installation.

## Decision

Keep official Lean in a subprocess as the E0 reference. Pursue one provider
with two ways to locate its immutable files. Qualify an exact system package
first. Keep a relocated official runtime as a comparison for release work.
Defer both public support and a recommendation to ship a single executable. The
[experiment](../proof-provider-experiment.md)
checked new policies with two much smaller Rust checkers. Neither checker can
tell Polean whether the right problems were solved. Both accepted an
environment with no job roots.

Leave the existing E0 path independent of this work. Allow a second provider
only after demonstrating the same binding, replay, and isolation guarantees
with a material installation benefit. Do not select one by archive size.

## Evidence and limits

The [reproduction notebook](../proof-provider-experiment.md) uses the pinned
Linux x86-64 tools, seven policy literals and all six claims. Official Lean and
both external kernels accepted 35 positive proofs and seven witness proofs over
finite rows. Deny-all failed both availability claims. These are prototype
results. They establish neither universal request coverage nor the four
separate assurances of admission, model correctness, translation, and runtime
correspondence.

| Candidate                         | Incremental payload, compressed / installed                        | Assurance and blocker                                                                            |
| --------------------------------- | ------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------ |
| System Lean proxy (upstream only) | 594 MB upstream archive / 3.14 GB full prefix, shared if installed | Reference kernel, exact distribution rebuild not qualified. Add 119 MB for worker and semantics. |
| Trimmed official                  | 196 MB / 735 MB including worker and semantics                     | Same replay on fixtures. Trace coverage and update closure unproved.                             |
| Precompiled proof worker          | Audit executable alone 119 MB installed                            | Replay measured. A new job builder still needs an authenticated kernel environment.              |
| Official C interface              | Unmeasured                                                         | Same runtime dependencies plus unsafe integration. No validated ABI adapter.                     |
| Nanoda                            | 0.89 MB / 2.35 MB                                                  | Compact experimental payload. New binding and audit code required. Panic observed.               |
| Con-ron                           | 1.46 MB / 3.96 MB                                                  | Verified mode only. Declined one encoding. Driver assumptions remain.                            |

_Table 1: Provider footprints, assurance evidence and release blockers._

Sizes are decimal, exclusive of the common frontend and conformance tools.
External figures omit the laboratory Python harness. See the notebook for
timings, dependencies, and what the copies actually contain.

## One contract at the application boundary

Keep policy semantics and the claim registry independent of installation. An
application port takes admitted canonical data, the complete normalized claim
selection, and limits. It returns observations for settlement, including the
provider identity, capability version, attempted strategies, root reports,
witnesses, and failures. A release manifest selects one adapter explicitly.
Build profiles could include system paths, private resources, or an
experimental external checker. Report compiled capabilities separately from
available and qualified ones. Never infer a provider from PATH, working
directory, project configuration, or failed execution. No new CLI setting is
proposed under ADR 0004.

Apply [technical design §§2.1, 6.2 and 7](../technical-design.md) throughout.

1. Reconstruct the exact six propositions independently from the caller's
   policy and fixed claim registry. Preserve atom order and duplicates.
   Regenerate fresh jobs in private storage from fixed templates. Never load
   submitted source, Lake configuration, plug-ins, or compiled modules.
2. Keep discovery separate. An enumerator or future solver may suggest a
   proof or witness. Only checked terms over pinned definitions count. Require
   every requested root once, correct theorem kind, exact ground tree including
   universes, and transitive axiom audit over types and values. Permit at most
   `propext`, `Quot.sound`, and `Classical.choice`. Reject native computation
   axioms, placeholders, forged definitions, and unapproved assumptions even
   behind opaque helpers.
3. Bind source, canonical IR, claims, profile, schema, query, options, proof
   package, foundation closure, axiom policy, orchestrator, producer and
   checker builds, runtime identities and enforced limits to evidence. Validate
   independently supplied inputs and regenerate on verification. Record
   execution provenance separately from logical dependencies. Treat the
   worker's report as a trusted observation under [ADR 0006][integrity].
4. Preserve [ADR 0002][claims]. Require checked concrete witnesses for
   `refuted`. Preserve individual results. Only complete proof and required
   conformance can yield `model_proved`. Keep translation labelled
   `trusted_frontend` and runtime correspondence `tested_agreement`. Reserve
   `unsupported` for source or a requested capability outside the profile.
   Return `unknown` when no available strategy settles an admitted query or a
   controlled limit leaves it unresolved. A missing required tool (including a
   solver binary), isolation failure, crash or broken protocol gives
   `tool_error`. Failed evidence bindings give `invalid_evidence` and oracle
   disagreement gives `conformance_mismatch`. Never retry with a weaker
   strategy, trust mode, or network download.

[Issue 97](https://github.com/leynos/polean/issues/97) can investigate Z3 and
cvc5 discovery independently.
[Issue 98](https://github.com/leynos/polean/issues/98) is its conditional
design follow-up. A finite-only build need not ship either solver. Any future
solver result needs reconstruction in the selected proof language and the same
settlement.

## Alternatives and trusted code

A release-built Lean worker could construct expressions with the official
kernel directly, skipping per-job source elaboration. The measured
`polean-audit` already replays declarations, but cannot construct jobs. Its
imported-environment axiom collection and replayed statement lookup still need
reconciliation. Compiling a Boolean evaluator alone would discard the proof.
Prototype a worker that builds the notebook's applications and audits the
actual checked environment before considering a bespoke runtime.

The [C interface][ffi] entails runtime and module initialization, thread
lifecycle, reference ownership, exception handling and link compatibility.
[lean-sys][sys] manually translates headers and advertises 4.23.0 at the
inspected revision. Establish header, symbol and calling convention parity with
4.35.0 before testing it. Embedding still needs definitions and native
libraries. A crash, allocator failure or uncancellable call would now affect
settlement. Prefer a supervised helper even when both sides use Rust.

For an external provider, export at release time from trusted modules with the
matching exporter. Preserve inductive families, recursors, universe parameters,
reduction rules and every transitive type and body dependency of checker,
soundness, witness and constructor roots. Authenticate the whole ordered
environment before interpreting identifiers. The measured root-directed closure
sufficed here. Minimality for E0 remains open.

Neither external kernel elaborates source or runs tactics. Rust constructs new
core terms and the checker rechecks the combined stream. A production adapter
must validate bounded indexing, uniqueness and ordering, reject shadowing and
hidden extra declarations, reconstruct ground statements and compute transitive
axioms from the same checked graph. Include the exporter, parser, interner,
name and universe resolver, foundation comparison, root extractor, axiom
walker, mode selection and result decoder in review. Keep the term builder
outside the logical trust boundary only if independent checking and binding
catch every wrong construction. Accepting a submitted export would require a
separate trust decision. Retain regeneration.

Nanoda 0.4.19 adds a Rust parser, type checker, arithmetic extensions and
configuration to the trusted base. Pin the hard axiom error setting. A panic is
a tool failure. Con-ron's shipped `--verified` help scopes its model and
consistency results to the Aeneas model and hypotheses about the stages
executed on file bytes. Do not credit the actual driver, parser integration,
I/O, compiler, arithmetic, OS, or Polean binding with end-to-end verification.
The [later upstream account][ron] describes broader modelled driver coverage.
It cannot upgrade this binary's guarantee. Exclude `--trusted`. Neither
consistency nor accepting a well-typed theorem authenticates its meaning.

## Packaging and platforms

- A distributor declares exact runtime dependencies and installs a protected
  manifest, proof package and helper under a versioned private libexec tree.
  Resolve absolute package-owned paths and stable file identities. Clear search
  paths, fix loader and import order, and reject writable overrides, shims,
  stale symlinks and mixed installations. Compare the full version, target,
  commit, executable, library, module and resource digests before use. A
  rebuilt or patched package needs a separately reviewed manifest derived from
  its sources, flags, patches, dependencies and build provenance. The same
  displayed version cannot inherit the [ADR 0003][pins] archive pin.
- Linux x86-64 GNU is the sole experiment target. The [release][release]
  also lists Linux AArch64, Darwin x86-64 and AArch64, and Windows archives. No
  BSD asset appeared. [FreeBSD ports][bsd] listed 4.37.1, outside the pin.
  Check ports dependency paths under the package prefix and Homebrew keg paths
  after upgrades. No matching Homebrew bottle or Linux distribution package was
  qualified. A formula could declare a versioned dependency and resolve its
  actual keg at install time. Revalidate after relocation.
- [ADR 0007][boundary] requires a delegated systemd user scope, memory and
  process limits, bubblewrap, offline storage isolation, bounded output,
  cancellation and full reaping. Probe each Linux host, including Linuxbrew.
  BSD jails or Capsicum and macOS sandboxing need separate demonstrations of
  equivalent enforcement. Missing isolation blocks execution on any target.
- For a relocatable archive, pair `bin/polean` with private versioned
  `libexec` binaries and read-only `share` manifests, modules and licences.
  Resolve relative to the installed executable. Package OPA separately or
  include its pinned 64,181,524 bytes. Keep Regorus features and version pinned
  in the frontend. Neither model checking nor a missing runtime can discharge
  the required OPA and Regorus comparisons.
- [cargo-binstall metadata][bins] can specify the following binary layout.
  It does not by itself establish that adjacent resources will be installed.

  ```toml
  [package.metadata.binstall]
  pkg-url = "{ repo }/releases/download/v{ version }/{ name }-{ target }.tgz"
  pkg-fmt = "tgz"
  bin-dir = "{ name }-{ target }/bin/{ bin }{ binary-ext }"
  ```

  Test a signed target-specific archive containing a single launcher with
  embedded resources, verified private extraction and subprocess execution.
  Measure extraction, disk duplication, concurrent starts, no-exec mounts and
  cleanup. Alternatively test declared companion binaries carrying resources.
  Do not rely on arbitrary sidecars or a source-build fallback. No installable
  Polean CLI exists yet. Require an actual fresh `cargo binstall polean`
  install followed by an offline local policy check without Lean, Lake, elan, a
  compiler or downloads before advertising it.

## Release consequences

Use the archive's `LICENSE` and `LICENSES` as inventory inputs. Lean and the
bundled external checkers carry Apache 2.0 terms. Preserve required licences,
notices and modification records. Audit the actual linked and vendored closure
per target, including Rust dependencies, LLVM exceptions, glibc and GNU MP
(LGPL v3 in the archive). Resolve corresponding source and relinking
obligations for static components before redistribution. Do the same for OPA
and Regorus. No licence clearance is inferred here.

Record source revisions, locks, build image, flags, target, dependency
inventory, hashes and signed provenance. Rebuild independently, compare outputs
and investigate drift. Track upstream fixes for every included component.
Revoke affected tuples and requalify replacements with negative controls,
differential replay and clean installs. Distribution security updates can
invalidate manifests. Private bundles transfer patch ownership to the release
team. Pin export format, extensions, checker build and mode together. The
[manual][kernels] describes 3.2.0 while this archive wrote 3.1.0. No forward
compatibility is assumed.

## Follow-on work

Repeat with 2.2.1–2.2.4 semantics, abstraction, witness and job acceptance,
then the 2.3 conformance pipeline. At [4.3.2](../roadmap.md), after 4.1.3 and
4.3.1, qualify resolution, replay depth, package origin and foundation
integrity against the [recorded controls][controls]. Include any independent
checker decision there. At 5.2.2, after 5.2.1 and 1.1.2, require sponsor
selection, licence review, signed reproducible builds and target-specific
offline install and update tests. These are release gates. The spike adds no
prerequisite to first-profile development and changes no roadmap item.

[claims]: adr-0002-first-profile-assurance-boundary.md
[pins]: adr-0003-pin-the-e0-toolchain-tuple.md
[integrity]: adr-0006-separate-proof-integrity-from-operational-integrity.md
[boundary]: adr-0007-enforce-the-execution-boundary-with-a-user-scope-and-bubblewrap.md
[controls]: ../lean-environment-integrity-findings.md
[ffi]: https://lean-lang.org/doc/reference/latest/Run-Time-Code/Foreign-Function-Interface/
[sys]: https://github.com/digama0/lean-sys/tree/cb1a8e4996120d6a7b10b31b2d2235c237b8336f
[ron]: https://github.com/leanprover/con-ron/tree/3b74be9028e95f1f6b40d164a4cb2ce0f23b4709
[release]: https://github.com/leanprover/lean4/releases/tag/v4.35.0
[bsd]: https://www.freshports.org/math/lean4/
[bins]: https://github.com/cargo-bins/cargo-binstall/blob/main/SUPPORT.md
[kernels]: https://lean-lang.org/doc/reference/latest/External-Kernels/
