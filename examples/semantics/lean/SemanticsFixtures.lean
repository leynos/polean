import Polean

/-!
# Fixed tenant-write fixtures

Hand-authored policies and requests for the development check. They are trusted
repository inputs, not public proof jobs and not generated from a template: each
decision they claim is read off the normative atom table in §5 of the technical
design, not off either evaluator.

The fixtures cover the baseline administrator rule and its weakened variant, the
strings that separate exact Unicode scalar-sequence equality from trimming,
case-folding or normalisation, a seventeen-atom body and a seventeen-rule policy
so an accidental ingress cap is visible, and requests that collide under `alpha`.

These types are the mathematical model, which has no transport-size limit. The
seventeen-atom and seventeen-rule cases are model examples; they do not
authorise those sizes at the Rust ingress, which stays at sixteen.
-/

namespace Polean.TenantWrite.Fixtures

open Polean.TenantWrite

/-! ## Requests -/

/-- A same-tenant administrator write of a locked resource. -/
def adminLockedWrite : Request where
  subject := ⟨"acme", "u-admin", "admin"⟩
  resource := ⟨"acme", "u-owner", true⟩
  action := "write"

/-- A cross-tenant administrator write: the tenant guard is the only atom that
fails. -/
def crossTenantAdminWrite : Request where
  subject := ⟨"acme", "u-admin", "admin"⟩
  resource := ⟨"globex", "u-owner", true⟩
  action := "write"

/-- A same-tenant administrator write of an unlocked resource. -/
def unlockedAdminWrite : Request where
  subject := ⟨"acme", "u-admin", "admin"⟩
  resource := ⟨"acme", "u-owner", false⟩
  action := "write"

/-- A same-tenant owner write of an unlocked resource. -/
def ownerUnlockedWrite : Request where
  subject := ⟨"acme", "u-owner", "member"⟩
  resource := ⟨"acme", "u-owner", false⟩
  action := "write"

/-- A same-tenant owner write of a locked resource. -/
def ownerLockedWrite : Request where
  subject := ⟨"acme", "u-owner", "member"⟩
  resource := ⟨"acme", "u-owner", true⟩
  action := "write"

/-- A same-tenant administrator read of a locked resource. -/
def adminLockedRead : Request where
  subject := ⟨"acme", "u-admin", "admin"⟩
  resource := ⟨"acme", "u-owner", true⟩
  action := "read"

/-- Every string empty, a valid request whose four string atoms are all true. -/
def allEmpty : Request where
  subject := ⟨"", "", ""⟩
  resource := ⟨"", "", true⟩
  action := ""

/-- Empty strings mixed with non-empty ones. -/
def mixedEmpty : Request where
  subject := ⟨"", "u-admin", "admin"⟩
  resource := ⟨"acme", "", true⟩
  action := "write"

/-- The role `Admin`, one case away from `admin`. -/
def capitalisedRole : Request where
  subject := ⟨"acme", "u-admin", "Admin"⟩
  resource := ⟨"acme", "u-owner", true⟩
  action := "write"

/-- The role `ADMIN`, one case-folding away from `admin`. -/
def shoutingRole : Request where
  subject := ⟨"acme", "u-admin", "ADMIN"⟩
  resource := ⟨"acme", "u-owner", true⟩
  action := "write"

/-- The action `write `, one trailing space away from `write`. -/
def trailingSpaceAction : Request where
  subject := ⟨"acme", "u-admin", "admin"⟩
  resource := ⟨"acme", "u-owner", true⟩
  action := "write "

/-- The action `Write`, one case away from `write`. -/
def capitalisedAction : Request where
  subject := ⟨"acme", "u-admin", "admin"⟩
  resource := ⟨"acme", "u-owner", true⟩
  action := "Write"

/-- The astral scalar U+1F600, spelled without a source escape because Lean's
`\u` escape takes exactly four hex digits. -/
def astralScalar : String := String.singleton (Char.ofNat 0x1F600)

/-- An astral scalar in both tenants, which therefore compares equal. -/
def astralTenant : Request where
  subject := ⟨astralScalar, "u-admin", "admin"⟩
  resource := ⟨astralScalar, "u-owner", true⟩
  action := "write"

/-- The composed scalar U+00E9 as the subject tenant. -/
def composedTenant : Request where
  subject := ⟨"\u00E9", "u-admin", "admin"⟩
  resource := ⟨"\u00E9", "u-owner", true⟩
  action := "write"

/-- U+0065 U+0301, canonically equivalent to U+00E9 but a distinct sequence. -/
def decomposedTenant : Request where
  subject := ⟨"e\u0301", "u-admin", "admin"⟩
  resource := ⟨"\u00E9", "u-owner", true⟩
  action := "write"

/-- The canonical order of the same two scalars: the second operand order. -/
def decomposedBothTenant : Request where
  subject := ⟨"e\u0301", "u-admin", "admin"⟩
  resource := ⟨"e\u0301", "u-owner", true⟩
  action := "write"

/-- The reversed comparison: U+00E9 as the subject and U+0065 U+0301 as the
resource, so a defect that normalised only one operand would surface. -/
def decomposedReversedTenant : Request where
  subject := ⟨"\u00E9", "u-admin", "admin"⟩
  resource := ⟨"e\u0301", "u-owner", true⟩
  action := "write"

/-! ## Policies -/

/-- The baseline: `[T,W,A] ∨ [T,W,O,U]`. -/
def baseline : Policy where
  rules :=
    [ ⟨.sameTenant, [.writeAction, .adminRole]⟩
    , ⟨.sameTenant, [.writeAction, .ownsResource, .unlocked]⟩ ]

/-- The weakened administrator rule `[W,A]`, with the tenant atom removed. -/
def weakenedAdmin : Policy where
  rules := [⟨.writeAction, [.adminRole]⟩]

/-- The empty policy, which no request satisfies. -/
def emptyPolicy : Policy where
  rules := []

/-- A body listing both `locked` and `unlocked`, which cannot hold. -/
def contradictory : Policy where
  rules := [⟨.locked, [.unlocked]⟩]

/-- The baseline with its first rule's atoms reordered: `[A,W,T]`. -/
def reorderedAdmin : Policy where
  rules := [⟨.adminRole, [.writeAction, .sameTenant]⟩]

/-- The baseline with a duplicated atom in its first rule: `[T,W,A,W]`. -/
def duplicatedAdmin : Policy where
  rules := [⟨.sameTenant, [.writeAction, .adminRole, .writeAction]⟩]

/-- A single rule holding seventeen copies of `sameTenant`, above the ingress
cap. -/
def seventeenAtoms : Policy where
  rules := [⟨.sameTenant, List.replicate 16 .sameTenant⟩]

/-- Seventeen copies of the single-atom rule `[T]`, above the ingress cap. -/
def seventeenRules : Policy where
  rules := List.replicate 17 ⟨.sameTenant, []⟩

/-! ## Facts collisions

Two different valid requests can share one abstraction, which is what makes the
abstraction a loss of information rather than a bijection. -/

/-- A second request with the same abstraction as `adminLockedWrite` but a
different subject identifier and resource owner, neither of which any atom of
the baseline observes. -/
def collidingAdminWrite : Request where
  subject := ⟨"acme", "u-other", "admin"⟩
  resource := ⟨"acme", "u-elsewhere", true⟩
  action := "write"

end Polean.TenantWrite.Fixtures
