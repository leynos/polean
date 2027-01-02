/-! Stand-alone models for issue 97. All propositions and proof terms are
    repository-owned. No solver text enters Lean. -/

structure Request where
  tenant : String
  resourceTenant : String
  action : String
  role : String
  subject : String
  owner : String
  locked : Bool

def reference (t w a o l : Bool) : Bool :=
  (t && w && a) || (t && w && o && !l)

def isolation : Prop :=
  ∀ t w a o l : Bool, reference t w a o l = true → t = true

def crossed (r : Request) : Bool :=
  (r.action == "write" && r.role == "admin") ||
  (r.tenant == r.resourceTenant && r.action == "write" &&
    r.subject == r.owner && !r.locked)

def exampleRequest : Request :=
  ⟨"tenant-a", "tenant-b", "write", "admin", "subject-a", "subject-b", false⟩

def violation : Prop :=
  crossed exampleRequest = true ∧ exampleRequest.tenant ≠ exampleRequest.resourceTenant

-- Proof: reconstructed
-- A core suggests retaining only the tenant guard shared by both branches.
theorem reconstructed : isolation := by
  intro t w a o l
  cases t <;> simp [reference]

-- Proof: exhaustive
-- Exhaustive, solver-free comparison on the same goal.
theorem exhaustive : isolation := by
  intro t w a o l
  cases t <;> cases w <;> cases a <;> cases o <;> cases l <;> decide

-- Proof: refuted
theorem refuted : violation := by unfold violation; decide
