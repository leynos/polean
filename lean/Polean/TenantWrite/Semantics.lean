import Polean.TenantWrite.Model

/-!
# Tenant-write semantics: declarative meaning and executable evaluation

Two descriptions of the same policy language live here, and the theorems relate
them.

The **declarative relations** say what a rule and a policy mean. `RuleHolds`
says every member of a rule's atom sequence holds; `PolicyHolds` says some
member rule holds. Both are stated with universal quantification, membership and
existence, over a predicate on atoms. They never call the executable evaluators
and never use `List.all` or `List.any`, so a defect in a fold cannot quietly
redefine what a policy means.

The **executable evaluators** compute a `Bool`. `requestAtom` reads the typed
request fields through its own six cases, including `unlocked`, which reads the
resource's `locked` field and negates it directly rather than reading `locked`.
`factAtom` reads the five fact fields and derives `unlocked` by negation.
`evalRequest` and `evalFacts` fold a body with conjunction and the rule list
with disjunction.

The normative atom meanings, which both columns below implement, are the table
in §5 of the technical design. T, W, A, O and L name the five observations.

`RequestAtomHolds` and `FactAtomHolds` follow that table. The results in this
module are correctness results about the executable folds and the declarative
relations — a checked correspondence between two descriptions of one meaning.
They do not establish anything about Rego, a runtime, or the authenticity of a
request's attributes.
-/

namespace Polean.TenantWrite

/-- The literal action the profile treats as a write. -/
def writeAction : String := "write"

/-- The literal role the profile treats as an administrator. -/
def adminRole : String := "admin"

/-! ## Declarative meaning

A rule holds when every member of its atom sequence satisfies the predicate, and
a policy holds when some member rule does. The predicate is a parameter, so the
same definitions interpret a policy over a request or over its abstraction. -/

/-- A rule holds when every atom in its body holds. -/
def RuleHolds (P : Atom → Prop) (rule : Rule) : Prop := ∀ a ∈ rule.atoms, P a

/-- A policy holds when some member rule holds. -/
def PolicyHolds (P : Atom → Prop) (policy : Policy) : Prop :=
  ∃ rule ∈ policy.rules, RuleHolds P rule

/-- The request-side meaning of one atom, following the §5 table. -/
def RequestAtomHolds (atom : Atom) (request : Request) : Prop :=
  match atom with
  | .sameTenant => request.subject.tenant = request.resource.tenant
  | .writeAction => request.action = writeAction
  | .adminRole => request.subject.role = adminRole
  | .ownsResource => request.subject.id = request.resource.owner
  | .locked => request.resource.locked = true
  | .unlocked => request.resource.locked = false

/-- The fact-side meaning of one atom. `unlocked` is the complement of `locked`,
not a sixth independent observation. -/
def FactAtomHolds (atom : Atom) (facts : Facts) : Prop :=
  match atom with
  | .sameTenant => facts.sameTenant = true
  | .writeAction => facts.writeAction = true
  | .adminRole => facts.adminRole = true
  | .ownsResource => facts.ownsResource = true
  | .locked => facts.locked = true
  | .unlocked => facts.locked = false

/-! ## Executable evaluation -/

/-- The value of one atom over the typed request. -/
def requestAtom (atom : Atom) (request : Request) : Bool :=
  match atom with
  | .sameTenant => request.subject.tenant == request.resource.tenant
  | .writeAction => request.action == writeAction
  | .adminRole => request.subject.role == adminRole
  | .ownsResource => request.subject.id == request.resource.owner
  | .locked => request.resource.locked
  | .unlocked => !request.resource.locked

/-- The value of one atom over the five facts. -/
def factAtom (atom : Atom) (facts : Facts) : Bool :=
  match atom with
  | .sameTenant => facts.sameTenant
  | .writeAction => facts.writeAction
  | .adminRole => facts.adminRole
  | .ownsResource => facts.ownsResource
  | .locked => facts.locked
  | .unlocked => !facts.locked

/-- Conjunction over a rule body. -/
def evalRule (P : Atom → Bool) (rule : Rule) : Bool := rule.atoms.all P

/-- Disjunction over a policy's rules. -/
def evalPolicy (P : Atom → Bool) (policy : Policy) : Bool := policy.rules.any (evalRule P)

/-- Evaluate a policy against the typed request. -/
def evalRequest (policy : Policy) (request : Request) : Bool :=
  evalPolicy (fun atom => requestAtom atom request) policy

/-- Evaluate a policy against the abstraction. -/
def evalFacts (policy : Policy) (facts : Facts) : Bool :=
  evalPolicy (fun atom => factAtom atom facts) policy

/-! ## String equality bridge

The evaluators compare strings with `==`; the relations state equality with
`=`. The two agree because `String` carries a lawful `BEq` instance. -/

/-- `==` is true exactly when the strings are equal. -/
theorem string_beq_eq_true (left right : String) :
    (left == right) = true ↔ left = right :=
  beq_iff_eq

/-! ## Atom correspondence

Each executable atom result is true exactly when its declarative relation holds,
and the request relation is equivalent to the fact relation at `alpha request`. -/

/-- A request atom evaluates to true exactly when its meaning holds. -/
theorem requestAtom_eq_true_iff (atom : Atom) (request : Request) :
    requestAtom atom request = true ↔ RequestAtomHolds atom request := by
  cases atom <;>
    simp [requestAtom, RequestAtomHolds]

/-- A fact atom evaluates to true exactly when its meaning holds. -/
theorem factAtom_eq_true_iff (atom : Atom) (facts : Facts) :
    factAtom atom facts = true ↔ FactAtomHolds atom facts := by
  cases atom <;> simp [factAtom, FactAtomHolds]

/-! ## Fold correspondence

Conjunction evaluates true exactly when every atom holds, and disjunction true
exactly when a rule holds. These are the two directions that stop a pair of
constant-`false` evaluators from satisfying the contract by agreeing. -/

/-- A rule evaluates true exactly when every atom in it holds. -/
theorem evalRule_eq_true_iff (P : Atom → Bool) (rule : Rule) :
    evalRule P rule = true ↔ ∀ atom ∈ rule.atoms, P atom = true :=
  List.all_eq_true

/-- A policy evaluates true exactly when some member rule holds. -/
theorem evalPolicy_eq_true_iff (P : Atom → Bool) (policy : Policy) :
    evalPolicy P policy = true ↔
      ∃ rule ∈ policy.rules, ∀ atom ∈ rule.atoms, P atom = true := by
  simp only [evalPolicy, List.any_eq_true, evalRule, List.all_eq_true]

/-- The request evaluator agrees with the declarative meaning. -/
theorem evalRequest_eq_true_iff (policy : Policy) (request : Request) :
    evalRequest policy request = true ↔
      PolicyHolds (fun atom => RequestAtomHolds atom request) policy := by
  simp only [evalRequest, evalPolicy, evalRule, PolicyHolds, RuleHolds,
    List.any_eq_true, List.all_eq_true, requestAtom_eq_true_iff]

/-- The fact evaluator agrees with the declarative meaning. -/
theorem evalFacts_eq_true_iff (policy : Policy) (facts : Facts) :
    evalFacts policy facts = true ↔
      PolicyHolds (fun atom => FactAtomHolds atom facts) policy := by
  simp only [evalFacts, evalPolicy, evalRule, PolicyHolds, RuleHolds,
    List.any_eq_true, List.all_eq_true, factAtom_eq_true_iff]

/-- A policy evaluates false exactly when no member rule holds. -/
theorem evalPolicy_eq_false_iff (P : Atom → Bool) (policy : Policy) :
    evalPolicy P policy = false ↔
      ¬ ∃ rule ∈ policy.rules, ∀ atom ∈ rule.atoms, P atom = true := by
  rw [Bool.eq_false_iff]
  constructor
  · intro hne
    rintro ⟨rule, hmem, hbody⟩
    exact hne ((evalPolicy_eq_true_iff P policy).mpr ⟨rule, hmem, hbody⟩)
  · intro hnex htrue
    obtain ⟨rule, hmem, hbody⟩ := (evalPolicy_eq_true_iff P policy).mp htrue
    exact hnex ⟨rule, hmem, hbody⟩

/-! ## Complement

`unlocked` is the negation of `locked` in both the relations and the
evaluators, so no request makes both true. This follows from Boolean negation,
not from a consistency premise excluding such requests. -/

/-- No request satisfies both `locked` and `unlocked`. -/
theorem requestAtom_locked_unlocked_exclusive (request : Request) :
    ¬ (RequestAtomHolds .locked request ∧ RequestAtomHolds .unlocked request) := by
  simp [RequestAtomHolds]

/-- No fact assignment satisfies both `locked` and `unlocked`. -/
theorem factAtom_locked_unlocked_exclusive (facts : Facts) :
    ¬ (FactAtomHolds .locked facts ∧ FactAtomHolds .unlocked facts) := by
  simp [FactAtomHolds]

/-- A body containing both `locked` and `unlocked` is false over any request. -/
theorem evalRequest_locked_unlocked_denied (rule : Rule) (request : Request)
    (hlocked : Atom.locked ∈ rule.atoms) (hunlocked : Atom.unlocked ∈ rule.atoms) :
    evalRequest ⟨[rule]⟩ request = false := by
  apply Bool.eq_false_iff.mpr
  intro htrue
  have hbody := (evalRequest_eq_true_iff ⟨[rule]⟩ request).mp htrue
  obtain ⟨member, hmem, hholds⟩ := hbody
  simp only [List.mem_singleton] at hmem
  subst hmem
  exact requestAtom_locked_unlocked_exclusive request
    ⟨hholds .locked hlocked, hholds .unlocked hunlocked⟩

/-! ## Order and multiplicity

Membership semantics make the decision insensitive to duplicate atoms and to
their order, although the representation retains both. The result is derived
from the quantified meaning; nothing here rewrites a policy. -/

/-- Two bodies with the same members evaluate alike over any request. -/
theorem evalRequest_body_extensional (left right : List Atom) (request : Request)
    (hmembers : ∀ atom, atom ∈ left ↔ atom ∈ right) :
    left.all (fun atom => requestAtom atom request) =
      right.all (fun atom => requestAtom atom request) := by
  apply Bool.eq_iff_iff.mpr
  rw [List.all_eq_true, List.all_eq_true]
  constructor
  · intro hall atom hmem
    exact hall atom ((hmembers atom).mpr hmem)
  · intro hall atom hmem
    exact hall atom ((hmembers atom).mp hmem)

/-- Duplicating an atom in a rule body does not change the request decision. -/
theorem evalRequest_duplicate_atom (atom : Atom) (tail : List Atom) (request : Request) :
    evalRequest ⟨[⟨atom, atom :: tail⟩]⟩ request = evalRequest ⟨[⟨atom, tail⟩]⟩ request := by
  unfold evalRequest evalPolicy evalRule Rule.atoms
  simp only [List.any_cons, List.any_nil]
  rw [List.all_cons, List.all_cons]
  cases requestAtom atom request <;> simp

end Polean.TenantWrite
