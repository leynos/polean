/-!
# The tenant-write request, policy and fact types

The types the frozen `polean.tenant-write.v0` experiment reasons about. They are
mathematical types, not decoded JSON: a request's strings are any finite valid
Unicode scalar sequence, with no transport cap, and a malformed document is not
a member of `Request`. Rejecting one belongs to the request decoder, not to a
policy decision.

A `Rule` is a head atom and a possibly empty tail, so `Rule.atoms` is non-empty
by construction and no non-emptiness premise appears on a theorem. A `Policy`
is a finite ordered list of rules and may be empty. Neither list is capped here:
every policy the Rust ingress admits is a member of this domain, and this model
says nothing about that mapping.

`Facts` carries five Boolean observations. `unlocked` is derived from `locked`
by negation and is deliberately absent from this structure, which is why six
atoms observe only five independent values.
-/

namespace Polean.TenantWrite

/-- One of the six atoms of the frozen profile. -/
inductive Atom where
  /-- Subject tenant equals resource tenant. -/
  | sameTenant
  /-- Action equals `"write"`. -/
  | writeAction
  /-- Subject role equals `"admin"`. -/
  | adminRole
  /-- Subject identifier equals resource owner. -/
  | ownsResource
  /-- The resource is locked. -/
  | locked
  /-- The resource is unlocked, the complement of `locked`. -/
  | unlocked
  deriving DecidableEq, Repr

/-- The requesting subject. -/
structure Subject where
  /-- The tenant the subject belongs to. -/
  tenant : String
  /-- The subject's identifier. -/
  id : String
  /-- The subject's role. -/
  role : String
  deriving DecidableEq, Repr

/-- The resource the action targets. -/
structure Resource where
  /-- The tenant that owns the resource. -/
  tenant : String
  /-- The subject identifier that owns the resource. -/
  owner : String
  /-- Whether the resource is locked. -/
  locked : Bool
  deriving DecidableEq, Repr

/-- A complete request: subject, resource and action. -/
structure Request where
  /-- Who is asking. -/
  subject : Subject
  /-- What is being asked for. -/
  resource : Resource
  /-- The requested action. -/
  action : String
  deriving DecidableEq, Repr

/-- A rule: a head atom and a possibly empty tail, interpreted as a conjunction. -/
structure Rule where
  /-- The first atom of the body. -/
  head : Atom
  /-- The remaining atoms of the body, in order. -/
  tail : List Atom
  deriving DecidableEq, Repr

/-- The rule's atom sequence, `head :: tail`. -/
def Rule.atoms (rule : Rule) : List Atom := rule.head :: rule.tail

/-- A policy: an ordered, possibly empty list of rules, interpreted as a
disjunction. -/
structure Policy where
  /-- The rules, in order. -/
  rules : List Rule
  deriving DecidableEq, Repr

/-- The five independent Boolean observations a policy can make. -/
structure Facts where
  /-- T: subject tenant equals resource tenant. -/
  sameTenant : Bool
  /-- W: the action is `"write"`. -/
  writeAction : Bool
  /-- A: the subject's role is `"admin"`. -/
  adminRole : Bool
  /-- O: the subject's identifier equals the resource owner. -/
  ownsResource : Bool
  /-- L: the resource is locked. -/
  locked : Bool
  deriving DecidableEq, Repr

/-! ## Shape

A rule's projection is non-empty because the head is always present. These are
the only shape facts the later theorems need; the policy list carries none. -/

/-- A rule's atom sequence is never empty. -/
theorem Rule.atoms_ne_nil (rule : Rule) : rule.atoms ≠ [] := by
  cases rule with
  | mk head tail => simp [Rule.atoms]

/-- A rule's atom sequence has positive length. -/
theorem Rule.atoms_length_pos (rule : Rule) : 0 < rule.atoms.length := by
  cases rule with
  | mk head tail => simp [Rule.atoms]

end Polean.TenantWrite
