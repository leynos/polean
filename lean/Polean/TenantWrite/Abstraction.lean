import Polean.TenantWrite.Semantics

/-!
# The exact request abstraction and its preservation theorem

`alpha` maps a typed request to five Boolean observations. It computes exactly
the five comparisons the profile can make, so six atoms collapse onto five
independent facts; `unlocked` is `locked` negated, not a sixth observation.

`abstraction_preserves` is the root result: for every policy and every typed
request, evaluating the policy over the request returns the same decision as
evaluating it over the abstraction. The statement is unconditional. In
particular, tenant equality is computed inside `alpha` and is never a premise,
so the theorem covers cross-tenant requests as readily as same-tenant ones.

The proof runs in two parts. `requestAtom_eq_factAtom_alpha` shows each
executable atom agrees with its fact-side counterpart at `alpha` by case
analysis over the six constructors. The fold lemmas then lift that pointwise
equality through the body conjunction and the rule disjunction. Both are proved
directly rather than assumed, so an evaluator that ignored its atoms cannot
satisfy either fold.

This says nothing about Rego, a policy runtime, or whether a request's
attributes are authentic. It relates two descriptions of one decision over
supplied values.
-/

namespace Polean.TenantWrite

/-- The abstraction: five Boolean observations of one request.

Each field is the same comparison the corresponding request atom makes, so
`requestAtom` and `factAtom` agree at this value by construction. -/
def alpha (request : Request) : Facts where
  sameTenant := request.subject.tenant == request.resource.tenant
  writeAction := request.action == writeAction
  adminRole := request.subject.role == adminRole
  ownsResource := request.subject.id == request.resource.owner
  locked := request.resource.locked

/-- The abstraction reads `locked` unchanged, and `unlocked` by negation. -/
theorem alpha_locked (request : Request) : (alpha request).locked = request.resource.locked :=
  rfl

/-! ## Atom preservation -/

/-- Every executable atom agrees between the request and its abstraction. -/
theorem requestAtom_eq_factAtom_alpha (atom : Atom) (request : Request) :
    requestAtom atom request = factAtom atom (alpha request) := by
  cases atom <;> rfl

/-- Every declarative atom meaning agrees between the request and its
abstraction. -/
theorem requestAtomHolds_iff_factAtomHolds_alpha (atom : Atom) (request : Request) :
    RequestAtomHolds atom request ↔ FactAtomHolds atom (alpha request) := by
  rw [← requestAtom_eq_true_iff, ← factAtom_eq_true_iff, requestAtom_eq_factAtom_alpha]

/-! ## Folds lift pointwise equality

These lemmas need no atom meaning: they say a fold over a body or a rule list
depends only on the atom function's values. That is what lets the atom-level
equality become a policy-level equality without induction over the six
constructors a second time. -/

/-- `List.all` is insensitive to a pointwise-equal predicate on a fixed list. -/
theorem list_all_congr (atoms : List Atom) (left right : Atom → Bool)
    (hpoint : ∀ atom, left atom = right atom) :
    atoms.all left = atoms.all right := by
  induction atoms with
  | nil => rfl
  | cons head tail ih =>
    simp only [List.all_cons, hpoint head, ih]

/-- `List.any` is insensitive to a pointwise-equal predicate on a fixed list. -/
theorem list_any_congr (rules : List Rule) (left right : Rule → Bool)
    (hpoint : ∀ rule, left rule = right rule) :
    rules.any left = rules.any right := by
  induction rules with
  | nil => rfl
  | cons head tail ih =>
    simp only [List.any_cons, hpoint head, ih]

/-- Body conjunction is preserved by the abstraction. -/
theorem evalRule_alpha (rule : Rule) (request : Request) :
    evalRule (fun atom => requestAtom atom request) rule =
      evalRule (fun atom => factAtom atom (alpha request)) rule :=
  list_all_congr rule.atoms _ _ (fun atom => requestAtom_eq_factAtom_alpha atom request)

/-- Rule disjunction is preserved by the abstraction. -/
theorem evalPolicy_alpha (policy : Policy) (request : Request) :
    evalPolicy (fun atom => requestAtom atom request) policy =
      evalPolicy (fun atom => factAtom atom (alpha request)) policy :=
  list_any_congr policy.rules _ _ (fun rule => evalRule_alpha rule request)

/-! ## The root theorem -/

/-- Evaluating a policy over a typed request agrees with evaluating it over the
request's abstraction.

This is the exact proposition V2 states. It has no premise beyond its two
arguments, so it applies to every policy in the model and every typed request,
including those with unrelated tenants. -/
theorem abstraction_preserves (policy : Policy) (request : Request) :
    evalRequest policy request = evalFacts policy (alpha request) :=
  evalPolicy_alpha policy request

/-- The same preservation, stated over the declarative meaning rather than the
executable folds. -/
theorem declarative_abstraction_preserves (policy : Policy) (request : Request) :
    PolicyHolds (fun atom => RequestAtomHolds atom request) policy ↔
      PolicyHolds (fun atom => FactAtomHolds atom (alpha request)) policy := by
  rw [← evalRequest_eq_true_iff, ← evalFacts_eq_true_iff, abstraction_preserves]

/-! ## Extensionality over representations

The representation keeps rule and atom order and multiplicity; the decision
does not observe them. These results are consequences of the quantified
meaning, not of an optimizer. -/

/-- Reordering the rules of a policy does not change its decision. -/
theorem evalPolicy_rules_perm (P : Atom → Bool) (left right : List Rule)
    (hperm : left.Perm right) :
    left.any (evalRule P) = right.any (evalRule P) := by
  induction hperm with
  | nil => rfl
  | cons head _ ih => simp only [List.any_cons, ih]
  | swap first second rest => simp only [List.any_cons, Bool.or_left_comm]
  | trans _ _ ih₁ ih₂ => exact ih₁.trans ih₂

/-- Reordering the atoms of a rule body does not change its contribution. -/
theorem evalRule_atoms_perm (P : Atom → Bool) (left right : List Atom)
    (hperm : left.Perm right) :
    left.all P = right.all P := by
  induction hperm with
  | nil => rfl
  | cons head _ ih => simp only [List.all_cons, ih]
  | swap first second rest => simp only [List.all_cons, Bool.and_left_comm]
  | trans _ _ ih₁ ih₂ => exact ih₁.trans ih₂

/-- Reordering a policy's rules does not change its request decision. -/
theorem evalRequest_rules_perm (policy : Policy) (rules : List Rule) (request : Request)
    (hperm : policy.rules.Perm rules) :
    evalRequest policy request = evalRequest ⟨rules⟩ request :=
  evalPolicy_rules_perm _ _ _ hperm

end Polean.TenantWrite
