import Polean.TenantWrite.Model
import Polean.TenantWrite.Semantics
import Polean.TenantWrite.Abstraction

/-!
# The Polean trusted theorem library

The import surface for the frozen `polean.tenant-write.v0` semantics. Future
work imports these modules rather than copying an evaluator: the enumeration and
witness construction in 2.2.2, and the generated policy jobs in 2.2.4, both
build on this library.

Nothing here is a production evaluator, a request decoder, or a public command.
The modules contain no `sorry`, no `admit`, no new axiom, no `native_decide` and
no partial definition, and they import only the Lean core — never `Lean`,
`Lean.Replay`, the audit worker, or a metaprogramming API. Their axiom
dependencies are the ones the kernel records for core `List` and `Bool` lemmas;
`examples/semantics/lean/SemanticsChecks.lean` guards them explicitly.
-/
