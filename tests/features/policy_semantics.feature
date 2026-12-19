Feature: Checked tenant-write semantics

  Development-check behaviours for the pinned Lean semantics. Each scenario
  builds a fresh copy of the trusted package and reads the result through the
  private observation boundary; none is a public command-line scenario.

  Scenario: The tenant guard changes the cross-tenant decision
    Given the fixed baseline and weakened administrator policies
    And a write request from an administrator in another tenant
    When the pinned Lean checks the fixed semantic examples
    Then the baseline decision is false
    And the weakened-policy decision is true
    And the universal abstraction theorem has its exact expected type

  Scenario: A conditional replacement is not the universal theorem
    Given a scratch theorem requiring equal tenants
    When the fixed check uses it at the unconditional abstraction type
    Then Lean rejects the expected theorem-type check
    And the development check does not report success

  Scenario: A shortcut cannot supply accepted semantic evidence
    Given a scratch witness with a native-computation axiom
    When the fixed axiom-dependency check runs
    Then the unexpected axiom is rejected
    And the development check does not report success
