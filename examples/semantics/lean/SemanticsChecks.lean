import Polean
import SemanticsFixtures

/-!
# Fixed semantic checks

The fixed use sites, witnesses and axiom guards the development check reads.
Each check states one proposition exactly, so a weakened theorem cannot satisfy
it, and each axiom guard pins the complete transitive axiom set the kernel
records for one root.

Every decision asserted here is read off the normative atom table in §5 of the
technical design. None is read off either evaluator, so a defect in both
evaluators that preserved their agreement would still fail these witnesses.

The checks are diagnostic, not a proof of anything beyond what they state. They
say nothing about Rego, a runtime, or the authenticity of request attributes.
-/

namespace Polean.TenantWrite.Checks

open Polean.TenantWrite
open Polean.TenantWrite.Fixtures

/-! ## Exact root types

Each is the proposition itself, with no added premise. A variant that required
equal tenants, or that quantified over a restricted request class, would not
typecheck here. -/

/-- The abstraction theorem, used at exactly the type V2 states. -/
example : ∀ (p : Policy) (r : Request), evalRequest p r = evalFacts p (alpha r) :=
  abstraction_preserves

/-- The executable/declarative correspondence, at its exact type. -/
example : ∀ (p : Policy) (r : Request),
    (evalRequest p r = true ↔ PolicyHolds (fun a => RequestAtomHolds a r) p) :=
  evalRequest_eq_true_iff

/-- The fact-side executable/declarative correspondence, at its exact type. -/
example : ∀ (p : Policy) (f : Facts),
    (evalFacts p f = true ↔ PolicyHolds (fun a => FactAtomHolds a f) p) :=
  evalFacts_eq_true_iff

/-- The atom correspondence, at its exact type. -/
example : ∀ (a : Atom) (r : Request),
    (requestAtom a r = true ↔ RequestAtomHolds a r) :=
  requestAtom_eq_true_iff

/-- Body extensionality, at its exact type: a shared membership relation decides
alike, with no order or multiplicity premise. -/
example : ∀ (left right : List Atom) (request : Request),
    (∀ atom, atom ∈ left ↔ atom ∈ right) →
      left.all (fun atom => requestAtom atom request) =
        right.all (fun atom => requestAtom atom request) :=
  evalRequest_body_extensional

/-- Duplicate-atom insensitivity, at its exact type. -/
example : ∀ (atom : Atom) (tail : List Atom) (request : Request),
    evalRequest ⟨[⟨atom, atom :: tail⟩]⟩ request = evalRequest ⟨[⟨atom, tail⟩]⟩ request :=
  evalRequest_duplicate_atom

/-- The declarative abstraction correspondence, at its exact type. -/
example : ∀ (policy : Policy) (request : Request),
    (PolicyHolds (fun atom => RequestAtomHolds atom request) policy ↔
      PolicyHolds (fun atom => FactAtomHolds atom (alpha request)) policy) :=
  declarative_abstraction_preserves

/-! ## Remaining library theorem types

The rest of the library's theorem inventory, each used at its exact expected
type as well as guarded below, so a weakened or restated declaration cannot
pass on its axiom guard alone. -/

/-- Rule non-emptiness, at its exact type. -/
example : ∀ (rule : Rule), rule.atoms ≠ [] :=
  Rule.atoms_ne_nil

/-- Positive rule-body length, at its exact type. -/
example : ∀ (rule : Rule), 0 < rule.atoms.length :=
  Rule.atoms_length_pos

/-- String equality, at its exact type. -/
example : ∀ (left right : String), (left == right) = true ↔ left = right :=
  string_beq_eq_true

/-- The fact-side atom correspondence, at its exact type. -/
example : ∀ (atom : Atom) (facts : Facts),
    (factAtom atom facts = true ↔ FactAtomHolds atom facts) :=
  factAtom_eq_true_iff

/-- Rule-fold correspondence, at its exact type. -/
example : ∀ (P : Atom → Bool) (rule : Rule),
    (evalRule P rule = true ↔ ∀ atom ∈ rule.atoms, P atom = true) :=
  evalRule_eq_true_iff

/-- Policy-fold correspondence, at its exact type. -/
example : ∀ (P : Atom → Bool) (policy : Policy),
    (evalPolicy P policy = true ↔
      ∃ rule ∈ policy.rules, ∀ atom ∈ rule.atoms, P atom = true) :=
  evalPolicy_eq_true_iff

/-- Policy-fold falsehood, at its exact type. -/
example : ∀ (P : Atom → Bool) (policy : Policy),
    (evalPolicy P policy = false ↔
      ¬ ∃ rule ∈ policy.rules, ∀ atom ∈ rule.atoms, P atom = true) :=
  evalPolicy_eq_false_iff

/-- Request-side locked/unlocked exclusivity, at its exact type. -/
example : ∀ (request : Request),
    ¬ (RequestAtomHolds .locked request ∧ RequestAtomHolds .unlocked request) :=
  requestAtom_locked_unlocked_exclusive

/-- Fact-side locked/unlocked exclusivity, at its exact type. -/
example : ∀ (facts : Facts),
    ¬ (FactAtomHolds .locked facts ∧ FactAtomHolds .unlocked facts) :=
  factAtom_locked_unlocked_exclusive

/-- Contradictory bodies are denied, at its exact type. -/
example : ∀ (rule : Rule) (request : Request),
    Atom.locked ∈ rule.atoms → Atom.unlocked ∈ rule.atoms →
      evalRequest ⟨[rule]⟩ request = false :=
  evalRequest_locked_unlocked_denied

/-- The abstraction preserves the locked observation, at its exact type. -/
example : ∀ (request : Request), (alpha request).locked = request.resource.locked :=
  alpha_locked

/-- Request and fact atom evaluation agree pointwise, at their exact type. -/
example : ∀ (atom : Atom) (request : Request),
    requestAtom atom request = factAtom atom (alpha request) :=
  requestAtom_eq_factAtom_alpha

/-- Declarative atom meanings agree across the abstraction, at their exact type. -/
example : ∀ (atom : Atom) (request : Request),
    (RequestAtomHolds atom request ↔ FactAtomHolds atom (alpha request)) :=
  requestAtomHolds_iff_factAtomHolds_alpha

/-- `List.all` respects pointwise equality, at its exact type. -/
example : ∀ (atoms : List Atom) (left right : Atom → Bool),
    (∀ atom, left atom = right atom) → atoms.all left = atoms.all right :=
  list_all_congr

/-- `List.any` respects pointwise equality, at its exact type. -/
example : ∀ (rules : List Rule) (left right : Rule → Bool),
    (∀ rule, left rule = right rule) → rules.any left = rules.any right :=
  list_any_congr

/-- Rule evaluation is invariant under the abstraction, at its exact type. -/
example : ∀ (rule : Rule) (request : Request),
    evalRule (fun atom => requestAtom atom request) rule =
      evalRule (fun atom => factAtom atom (alpha request)) rule :=
  evalRule_alpha

/-- Policy evaluation is invariant under the abstraction, at its exact type. -/
example : ∀ (policy : Policy) (request : Request),
    evalPolicy (fun atom => requestAtom atom request) policy =
      evalPolicy (fun atom => factAtom atom (alpha request)) policy :=
  evalPolicy_alpha

/-- Rule-list permutation invariance, at its exact type. -/
example : ∀ (P : Atom → Bool) (left right : List Rule),
    left.Perm right → left.any (evalRule P) = right.any (evalRule P) :=
  evalPolicy_rules_perm

/-- Atom-list permutation invariance, at its exact type. -/
example : ∀ (P : Atom → Bool) (left right : List Atom),
    left.Perm right → left.all P = right.all P :=
  evalRule_atoms_perm

/-- Policy rule-list permutation invariance, at its exact type. -/
example : ∀ (policy : Policy) (rules : List Rule) (request : Request),
    policy.rules.Perm rules → evalRequest policy request = evalRequest ⟨rules⟩ request :=
  evalRequest_rules_perm

/-! ## Policy decisions -/

/-- The baseline allows a same-tenant administrator write of a locked resource. -/
theorem baseline_allows_admin_locked : evalRequest baseline adminLockedWrite = true := by
  decide

/-- The baseline denies the same request from another tenant. -/
theorem baseline_denies_cross_tenant : evalRequest baseline crossTenantAdminWrite = false := by
  decide

/-- The baseline allows a same-tenant owner write of an unlocked resource. -/
theorem baseline_allows_owner_unlocked : evalRequest baseline ownerUnlockedWrite = true := by
  decide

/-- The baseline denies a same-tenant owner write of a locked resource. -/
theorem baseline_denies_owner_locked : evalRequest baseline ownerLockedWrite = false := by
  decide

/-- The baseline denies a non-write action. -/
theorem baseline_denies_read : evalRequest baseline adminLockedRead = false := by
  decide

/-- The empty policy denies every request, shown at one concrete request. -/
theorem empty_policy_denies : evalRequest emptyPolicy adminLockedWrite = false := by
  decide

/-- The empty policy denies every request, universally. -/
theorem empty_policy_denies_all (r : Request) : evalRequest emptyPolicy r = false := by
  simp [emptyPolicy, evalRequest, evalPolicy]

/-- The weakened rule allows the cross-tenant administrator write the baseline
denies. This is the tenant guard's contribution, as a semantic example. -/
theorem weakened_allows_cross_tenant : evalRequest weakenedAdmin crossTenantAdminWrite = true := by
  decide

/-- A body holding both `locked` and `unlocked` denies every request, at one
concrete request. -/
theorem contradictory_denies : evalRequest contradictory adminLockedWrite = false := by
  decide

/-! ## Order and multiplicity -/

/-- Reordering a rule's atoms does not change the decision. -/
theorem reordered_agrees : evalRequest reorderedAdmin adminLockedWrite =
    evalRequest baseline adminLockedWrite := by
  decide

/-- Duplicating an atom does not change the decision. -/
theorem duplicated_agrees : evalRequest duplicatedAdmin adminLockedWrite =
    evalRequest baseline adminLockedWrite := by
  decide

/-- The seventeen-atom body is a model example above the ingress cap. -/
theorem seventeen_atoms_holds : evalRequest seventeenAtoms adminLockedWrite = true := by
  decide

/-- The seventeen-rule policy is a model example above the ingress cap. -/
theorem seventeen_rules_holds : evalRequest seventeenRules adminLockedWrite = true := by
  decide

/-! ## Atom witnesses

Both outcomes for each atom, each on a request that isolates it where the
construction allows. -/

/-- `sameTenant` is true here. -/
theorem witness_same_tenant_true : requestAtom .sameTenant adminLockedWrite = true := by decide
/-- `sameTenant` is false here. -/
theorem witness_same_tenant_false : requestAtom .sameTenant crossTenantAdminWrite = false := by decide
/-- `writeAction` is true here. -/
theorem witness_write_true : requestAtom .writeAction adminLockedWrite = true := by decide
/-- `writeAction` is false for a read. -/
theorem witness_write_false : requestAtom .writeAction adminLockedRead = false := by decide
/-- `adminRole` is true here. -/
theorem witness_admin_true : requestAtom .adminRole adminLockedWrite = true := by decide
/-- `adminRole` is false for a member. -/
theorem witness_admin_false : requestAtom .adminRole ownerUnlockedWrite = false := by decide
/-- `ownsResource` is true here. -/
theorem witness_owns_true : requestAtom .ownsResource ownerUnlockedWrite = true := by decide
/-- `ownsResource` is false for a different identifier. -/
theorem witness_owns_false : requestAtom .ownsResource adminLockedWrite = false := by decide
/-- `locked` is true here. -/
theorem witness_locked_true : requestAtom .locked adminLockedWrite = true := by decide
/-- `locked` is false for an unlocked resource. -/
theorem witness_locked_false : requestAtom .locked ownerUnlockedWrite = false := by decide
/-- `unlocked` is true for an unlocked resource. -/
theorem witness_unlocked_true : requestAtom .unlocked ownerUnlockedWrite = true := by decide
/-- `unlocked` is false for a locked resource. -/
theorem witness_unlocked_false : requestAtom .unlocked adminLockedWrite = false := by decide

/-- The fact set where every observation is true. -/
def allFactsTrue : Facts where
  sameTenant := true
  writeAction := true
  adminRole := true
  ownsResource := true
  locked := true

/-- The fact set where every observation is false. -/
def allFactsFalse : Facts where
  sameTenant := false
  writeAction := false
  adminRole := false
  ownsResource := false
  locked := false

/-- `sameTenant` is true at `allFactsTrue`. -/
theorem witness_fact_same_tenant_true : factAtom .sameTenant allFactsTrue = true := by decide
/-- `sameTenant` is false at `allFactsFalse`. -/
theorem witness_fact_same_tenant_false : factAtom .sameTenant allFactsFalse = false := by decide
/-- `writeAction` is true at `allFactsTrue`. -/
theorem witness_fact_write_true : factAtom .writeAction allFactsTrue = true := by decide
/-- `writeAction` is false at `allFactsFalse`. -/
theorem witness_fact_write_false : factAtom .writeAction allFactsFalse = false := by decide
/-- `adminRole` is true at `allFactsTrue`. -/
theorem witness_fact_admin_true : factAtom .adminRole allFactsTrue = true := by decide
/-- `adminRole` is false at `allFactsFalse`. -/
theorem witness_fact_admin_false : factAtom .adminRole allFactsFalse = false := by decide
/-- `ownsResource` is true at `allFactsTrue`. -/
theorem witness_fact_owns_true : factAtom .ownsResource allFactsTrue = true := by decide
/-- `ownsResource` is false at `allFactsFalse`. -/
theorem witness_fact_owns_false : factAtom .ownsResource allFactsFalse = false := by decide
/-- `locked` is true at `allFactsTrue`. -/
theorem witness_fact_locked_true : factAtom .locked allFactsTrue = true := by decide
/-- `locked` is false at `allFactsFalse`. -/
theorem witness_fact_locked_false : factAtom .locked allFactsFalse = false := by decide
/-- `unlocked` is the complement: false at `allFactsTrue`. -/
theorem witness_fact_unlocked_false : factAtom .unlocked allFactsTrue = false := by decide
/-- `unlocked` is the complement: true at `allFactsFalse`. -/
theorem witness_fact_unlocked_true : factAtom .unlocked allFactsFalse = true := by decide

/-! ## Exact string equality

None of these is normalised, trimmed, case-folded or alias-resolved. Each
decision follows from exact Unicode scalar-sequence equality. -/

/-- Every string empty is still a valid request. Empty equals empty, so the two
tenant and identifier comparisons hold, while the empty action and role are
distinct from the constants `"write"` and `"admin"`. -/
theorem all_empty_atoms :
    requestAtom .sameTenant allEmpty = true ∧ requestAtom .ownsResource allEmpty = true ∧
      requestAtom .writeAction allEmpty = false ∧ requestAtom .adminRole allEmpty = false := by
  decide

/-- Empty and non-empty tenants are distinct. -/
theorem mixed_empty_tenant_differs : requestAtom .sameTenant mixedEmpty = false := by decide

/-- `Admin` is not `admin`. -/
theorem capitalised_role_differs : requestAtom .adminRole capitalisedRole = false := by decide

/-- `ADMIN` is not `admin`. -/
theorem shouting_role_differs : requestAtom .adminRole shoutingRole = false := by decide

/-- `write ` with a trailing space is not `write`. -/
theorem trailing_space_action_differs : requestAtom .writeAction trailingSpaceAction = false := by
  decide

/-- `Write` is not `write`. -/
theorem capitalised_action_differs : requestAtom .writeAction capitalisedAction = false := by
  decide

/-- An astral scalar compares equal to itself. -/
theorem astral_tenant_equal : requestAtom .sameTenant astralTenant = true := by decide

/-- U+00E9 as the subject tenant and as the resource tenant are equal. -/
theorem composed_tenant_equal : requestAtom .sameTenant composedTenant = true := by decide

/-- U+0065 U+0301 and U+00E9 are a distinct sequence even though they are
canonically equivalent. -/
theorem decomposed_tenant_differs : requestAtom .sameTenant decomposedTenant = false := by
  decide

/-- The same decomposition on both sides is equal, so the difference above is
between the two forms and not an artefact of one operand. -/
theorem decomposed_both_equal : requestAtom .sameTenant decomposedBothTenant = true := by
  decide

/-- The reversed comparison is unequal for the same reason, so the difference
holds in both operand orders rather than only one. -/
theorem decomposed_reversed_differs :
    requestAtom .sameTenant decomposedReversedTenant = false := by
  decide

/-! ## Abstraction collisions

Two different requests can share one abstraction, which is information loss
rather than a bijection. -/

/-- Two distinct valid requests share an abstraction. -/
theorem alpha_collision :
    alpha adminLockedWrite = alpha collidingAdminWrite ∧
      adminLockedWrite ≠ collidingAdminWrite := by
  decide

/-- The colliding request decides the same as the original, because the atoms it
differs on are ones the baseline does not observe. -/
theorem alpha_collision_agrees :
    evalRequest baseline adminLockedWrite = evalRequest baseline collidingAdminWrite := by
  decide

/-- The baseline's `evalFacts` sees only the abstraction, so both requests agree
there too. -/
theorem alpha_collision_agrees_facts :
    evalFacts baseline (alpha adminLockedWrite) = evalFacts baseline (alpha collidingAdminWrite) := by
  decide

/-! ## Axiom guards

The complete transitive axiom sets observed on the pinned toolchain. Nothing
here depends on `Classical.choice`, and nothing outside `propext` and
`Quot.sound` appears. The root theorem depends on `propext` alone. -/

/-- info: 'Polean.TenantWrite.abstraction_preserves' depends on axioms: [propext] -/
#guard_msgs in
#print axioms abstraction_preserves

/-- info: 'Polean.TenantWrite.requestAtom_eq_factAtom_alpha' does not depend on any axioms -/
#guard_msgs in
#print axioms requestAtom_eq_factAtom_alpha

/-- info: 'Polean.TenantWrite.evalRequest_eq_true_iff' depends on axioms: [propext, Quot.sound] -/
#guard_msgs in
#print axioms evalRequest_eq_true_iff

/-- info: 'Polean.TenantWrite.evalFacts_eq_true_iff' depends on axioms: [propext, Quot.sound] -/
#guard_msgs in
#print axioms evalFacts_eq_true_iff

/-- info: 'Polean.TenantWrite.evalPolicy_eq_false_iff' depends on axioms: [propext, Quot.sound] -/
#guard_msgs in
#print axioms evalPolicy_eq_false_iff

/-- info: 'Polean.TenantWrite.evalRequest_locked_unlocked_denied' depends on axioms: [propext, Quot.sound] -/
#guard_msgs in
#print axioms evalRequest_locked_unlocked_denied

/-- info: 'Polean.TenantWrite.evalRequest_rules_perm' depends on axioms: [propext] -/
#guard_msgs in
#print axioms evalRequest_rules_perm

/-- info: 'Polean.TenantWrite.evalRule_atoms_perm' depends on axioms: [propext] -/
#guard_msgs in
#print axioms evalRule_atoms_perm

/-- info: 'Polean.TenantWrite.Checks.baseline_denies_cross_tenant' does not depend on any axioms -/
#guard_msgs in
#print axioms baseline_denies_cross_tenant

/-- info: 'Polean.TenantWrite.Checks.alpha_collision' does not depend on any axioms -/
#guard_msgs in
#print axioms alpha_collision

/-- info: 'Polean.TenantWrite.Checks.seventeen_atoms_holds' does not depend on any axioms -/
#guard_msgs in
#print axioms seventeen_atoms_holds

/-- info: 'Polean.TenantWrite.Checks.witness_fact_unlocked_true' does not depend on any axioms -/
#guard_msgs in
#print axioms witness_fact_unlocked_true

/-- info: 'Polean.TenantWrite.Checks.decomposed_reversed_differs' does not depend on any axioms -/
#guard_msgs in
#print axioms decomposed_reversed_differs

/-- info: 'Polean.TenantWrite.Checks.seventeen_rules_holds' does not depend on any axioms -/
#guard_msgs in
#print axioms seventeen_rules_holds

/-- info: 'Polean.TenantWrite.evalRequest_body_extensional' depends on axioms: [propext, Quot.sound] -/
#guard_msgs in
#print axioms evalRequest_body_extensional

/-- info: 'Polean.TenantWrite.evalRequest_duplicate_atom' depends on axioms: [propext] -/
#guard_msgs in
#print axioms evalRequest_duplicate_atom

/-- info: 'Polean.TenantWrite.declarative_abstraction_preserves' depends on axioms: [propext, Quot.sound] -/
#guard_msgs in
#print axioms declarative_abstraction_preserves

/-- info: 'Polean.TenantWrite.requestAtom_locked_unlocked_exclusive' depends on axioms: [propext] -/
#guard_msgs in
#print axioms requestAtom_locked_unlocked_exclusive

/-- info: 'Polean.TenantWrite.factAtom_locked_unlocked_exclusive' depends on axioms: [propext] -/
#guard_msgs in
#print axioms factAtom_locked_unlocked_exclusive

/-- info: 'Polean.TenantWrite.requestAtomHolds_iff_factAtomHolds_alpha' depends on axioms: [propext] -/
#guard_msgs in
#print axioms requestAtomHolds_iff_factAtomHolds_alpha

/-- info: 'Polean.TenantWrite.Rule.atoms_length_pos' depends on axioms: [propext] -/
#guard_msgs in
#print axioms Rule.atoms_length_pos

/-- info: 'Polean.TenantWrite.Rule.atoms_ne_nil' depends on axioms: [propext] -/
#guard_msgs in
#print axioms Rule.atoms_ne_nil

/-- info: 'Polean.TenantWrite.string_beq_eq_true' does not depend on any axioms -/
#guard_msgs in
#print axioms string_beq_eq_true

/-- info: 'Polean.TenantWrite.requestAtom_eq_true_iff' depends on axioms: [propext] -/
#guard_msgs in
#print axioms requestAtom_eq_true_iff

/-- info: 'Polean.TenantWrite.factAtom_eq_true_iff' depends on axioms: [propext] -/
#guard_msgs in
#print axioms factAtom_eq_true_iff

/-- info: 'Polean.TenantWrite.evalRule_eq_true_iff' depends on axioms: [propext, Quot.sound] -/
#guard_msgs in
#print axioms evalRule_eq_true_iff

/-- info: 'Polean.TenantWrite.evalPolicy_eq_true_iff' depends on axioms: [propext, Quot.sound] -/
#guard_msgs in
#print axioms evalPolicy_eq_true_iff

/-- info: 'Polean.TenantWrite.alpha_locked' does not depend on any axioms -/
#guard_msgs in
#print axioms alpha_locked

/-- info: 'Polean.TenantWrite.list_all_congr' depends on axioms: [propext] -/
#guard_msgs in
#print axioms list_all_congr

/-- info: 'Polean.TenantWrite.list_any_congr' depends on axioms: [propext] -/
#guard_msgs in
#print axioms list_any_congr

/-- info: 'Polean.TenantWrite.evalRule_alpha' depends on axioms: [propext] -/
#guard_msgs in
#print axioms evalRule_alpha

/-- info: 'Polean.TenantWrite.evalPolicy_alpha' depends on axioms: [propext] -/
#guard_msgs in
#print axioms evalPolicy_alpha

/-- info: 'Polean.TenantWrite.evalPolicy_rules_perm' depends on axioms: [propext] -/
#guard_msgs in
#print axioms evalPolicy_rules_perm

/-- info: 'Polean.TenantWrite.Checks.baseline_allows_admin_locked' does not depend on any axioms -/
#guard_msgs in
#print axioms baseline_allows_admin_locked

/-- info: 'Polean.TenantWrite.Checks.baseline_allows_owner_unlocked' does not depend on any axioms -/
#guard_msgs in
#print axioms baseline_allows_owner_unlocked

/-- info: 'Polean.TenantWrite.Checks.baseline_denies_owner_locked' does not depend on any axioms -/
#guard_msgs in
#print axioms baseline_denies_owner_locked

/-- info: 'Polean.TenantWrite.Checks.baseline_denies_read' does not depend on any axioms -/
#guard_msgs in
#print axioms baseline_denies_read

/-- info: 'Polean.TenantWrite.Checks.empty_policy_denies' does not depend on any axioms -/
#guard_msgs in
#print axioms empty_policy_denies

/-- info: 'Polean.TenantWrite.Checks.empty_policy_denies_all' depends on axioms: [propext] -/
#guard_msgs in
#print axioms empty_policy_denies_all

/-- info: 'Polean.TenantWrite.Checks.weakened_allows_cross_tenant' does not depend on any axioms -/
#guard_msgs in
#print axioms weakened_allows_cross_tenant

/-- info: 'Polean.TenantWrite.Checks.contradictory_denies' does not depend on any axioms -/
#guard_msgs in
#print axioms contradictory_denies

/-- info: 'Polean.TenantWrite.Checks.reordered_agrees' does not depend on any axioms -/
#guard_msgs in
#print axioms reordered_agrees

/-- info: 'Polean.TenantWrite.Checks.duplicated_agrees' does not depend on any axioms -/
#guard_msgs in
#print axioms duplicated_agrees

/-- info: 'Polean.TenantWrite.Checks.witness_same_tenant_true' does not depend on any axioms -/
#guard_msgs in
#print axioms witness_same_tenant_true

/-- info: 'Polean.TenantWrite.Checks.witness_same_tenant_false' does not depend on any axioms -/
#guard_msgs in
#print axioms witness_same_tenant_false

/-- info: 'Polean.TenantWrite.Checks.witness_write_true' does not depend on any axioms -/
#guard_msgs in
#print axioms witness_write_true

/-- info: 'Polean.TenantWrite.Checks.witness_write_false' does not depend on any axioms -/
#guard_msgs in
#print axioms witness_write_false

/-- info: 'Polean.TenantWrite.Checks.witness_admin_true' does not depend on any axioms -/
#guard_msgs in
#print axioms witness_admin_true

/-- info: 'Polean.TenantWrite.Checks.witness_admin_false' does not depend on any axioms -/
#guard_msgs in
#print axioms witness_admin_false

/-- info: 'Polean.TenantWrite.Checks.witness_owns_true' does not depend on any axioms -/
#guard_msgs in
#print axioms witness_owns_true

/-- info: 'Polean.TenantWrite.Checks.witness_owns_false' does not depend on any axioms -/
#guard_msgs in
#print axioms witness_owns_false

/-- info: 'Polean.TenantWrite.Checks.witness_locked_true' does not depend on any axioms -/
#guard_msgs in
#print axioms witness_locked_true

/-- info: 'Polean.TenantWrite.Checks.witness_locked_false' does not depend on any axioms -/
#guard_msgs in
#print axioms witness_locked_false

/-- info: 'Polean.TenantWrite.Checks.witness_unlocked_true' does not depend on any axioms -/
#guard_msgs in
#print axioms witness_unlocked_true

/-- info: 'Polean.TenantWrite.Checks.witness_unlocked_false' does not depend on any axioms -/
#guard_msgs in
#print axioms witness_unlocked_false

/-- info: 'Polean.TenantWrite.Checks.witness_fact_same_tenant_true' does not depend on any axioms -/
#guard_msgs in
#print axioms witness_fact_same_tenant_true

/-- info: 'Polean.TenantWrite.Checks.witness_fact_same_tenant_false' does not depend on any axioms -/
#guard_msgs in
#print axioms witness_fact_same_tenant_false

/-- info: 'Polean.TenantWrite.Checks.witness_fact_write_true' does not depend on any axioms -/
#guard_msgs in
#print axioms witness_fact_write_true

/-- info: 'Polean.TenantWrite.Checks.witness_fact_write_false' does not depend on any axioms -/
#guard_msgs in
#print axioms witness_fact_write_false

/-- info: 'Polean.TenantWrite.Checks.witness_fact_admin_true' does not depend on any axioms -/
#guard_msgs in
#print axioms witness_fact_admin_true

/-- info: 'Polean.TenantWrite.Checks.witness_fact_admin_false' does not depend on any axioms -/
#guard_msgs in
#print axioms witness_fact_admin_false

/-- info: 'Polean.TenantWrite.Checks.witness_fact_owns_true' does not depend on any axioms -/
#guard_msgs in
#print axioms witness_fact_owns_true

/-- info: 'Polean.TenantWrite.Checks.witness_fact_owns_false' does not depend on any axioms -/
#guard_msgs in
#print axioms witness_fact_owns_false

/-- info: 'Polean.TenantWrite.Checks.witness_fact_locked_true' does not depend on any axioms -/
#guard_msgs in
#print axioms witness_fact_locked_true

/-- info: 'Polean.TenantWrite.Checks.witness_fact_locked_false' does not depend on any axioms -/
#guard_msgs in
#print axioms witness_fact_locked_false

/-- info: 'Polean.TenantWrite.Checks.witness_fact_unlocked_false' does not depend on any axioms -/
#guard_msgs in
#print axioms witness_fact_unlocked_false

/-- info: 'Polean.TenantWrite.Checks.all_empty_atoms' does not depend on any axioms -/
#guard_msgs in
#print axioms all_empty_atoms

/-- info: 'Polean.TenantWrite.Checks.mixed_empty_tenant_differs' does not depend on any axioms -/
#guard_msgs in
#print axioms mixed_empty_tenant_differs

/-- info: 'Polean.TenantWrite.Checks.capitalised_role_differs' does not depend on any axioms -/
#guard_msgs in
#print axioms capitalised_role_differs

/-- info: 'Polean.TenantWrite.Checks.shouting_role_differs' does not depend on any axioms -/
#guard_msgs in
#print axioms shouting_role_differs

/-- info: 'Polean.TenantWrite.Checks.trailing_space_action_differs' does not depend on any axioms -/
#guard_msgs in
#print axioms trailing_space_action_differs

/-- info: 'Polean.TenantWrite.Checks.capitalised_action_differs' does not depend on any axioms -/
#guard_msgs in
#print axioms capitalised_action_differs

/-- info: 'Polean.TenantWrite.Checks.astral_tenant_equal' depends on axioms: [propext] -/
#guard_msgs in
#print axioms astral_tenant_equal

/-- info: 'Polean.TenantWrite.Checks.composed_tenant_equal' does not depend on any axioms -/
#guard_msgs in
#print axioms composed_tenant_equal

/-- info: 'Polean.TenantWrite.Checks.decomposed_tenant_differs' does not depend on any axioms -/
#guard_msgs in
#print axioms decomposed_tenant_differs

/-- info: 'Polean.TenantWrite.Checks.decomposed_both_equal' does not depend on any axioms -/
#guard_msgs in
#print axioms decomposed_both_equal

/-- info: 'Polean.TenantWrite.Checks.alpha_collision_agrees' does not depend on any axioms -/
#guard_msgs in
#print axioms alpha_collision_agrees

/-- info: 'Polean.TenantWrite.Checks.alpha_collision_agrees_facts' does not depend on any axioms -/
#guard_msgs in
#print axioms alpha_collision_agrees_facts

end Polean.TenantWrite.Checks
