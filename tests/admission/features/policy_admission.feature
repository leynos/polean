Feature: Admission of polean.tenant-write.v0 sources

  Admission decides profile membership only. It proves no requirement and
  says nothing about translation, any runtime, or tenant isolation.

  Scenario: The baseline is admitted with its committed IR
    Given the baseline tenant-write source
    When the library admits it
    Then the policy equals examples/tenant-write/policy.json
    And the source map has one rule entry per rule and one span per atom

  Scenario: The weakened administrator rule is admitted
    Given the cross-tenant-admin mutation source
    When the library admits it
    Then the policy equals its committed policy.json
    And the first rule has no same_tenant atom

  Scenario Outline: Each comparison maps to its atom
    Given a one-rule source whose only comparison is <comparison>
    When the library admits it
    Then the only atom is <atom>
    And the atom span covers exactly the comparison

    Examples:
      | comparison                                    | atom          |
      | input.subject.tenant == input.resource.tenant | same_tenant   |
      | input.action == "write"                       | write_action  |
      | input.subject.role == "admin"                 | admin_role    |
      | input.subject.id == input.resource.owner      | owns_resource |
      | input.resource.locked == true                 | locked        |
      | input.resource.locked == false                | unlocked      |

  Scenario Outline: Reversed operands are unsupported
    Given a one-rule source whose only comparison is <reversed>
    When the library admits it
    Then it is rejected at the profile stage with code atom.unknown
    And the disposition is unsupported
    And the span covers exactly the comparison on a frontend basis

    Examples:
      | reversed                                      |
      | input.resource.tenant == input.subject.tenant |
      | "write" == input.action                       |
      | "admin" == input.subject.role                 |
      | input.resource.owner == input.subject.id      |
      | true == input.resource.locked                 |
      | false == input.resource.locked                |

  Scenario: A metadata annotation is refused although the frontend drops it
    Given the baseline source preceded by a METADATA comment block
    When the library admits it
    Then it is rejected at the recognizer stage with code trivia.metadata
    And the span starts at the comment's first byte on a recognizer basis

  Scenario: A parenthesized comparison is refused although the frontend drops it
    Given the baseline source with one comparison wrapped in parentheses
    When the library admits it
    Then it is rejected at the recognizer stage with code token.mismatch
    And the span starts at the opening parenthesis

  Scenario: A byte the profile does not permit is refused
    Given the baseline source with a non-ASCII character in a comment
    When the library admits it
    Then it is rejected at the recognizer stage with code trivia.byte
    And the span covers the whole character

  Scenario: An unsupported construct in an unreachable rule is refused
    Given the baseline source followed by a rule that uses not
    When the library admits it
    Then it is rejected at the profile stage with code literal.kind
    And the span lies inside the added rule

  Scenario: A seventeenth rule is refused
    Given a source with seventeen admitted rules
    When the library admits it
    Then it is rejected at the profile stage with code rule.limit

  Scenario: A missing default has no locus
    Given the baseline source without its default rule
    When the library admits it
    Then it is rejected at the profile stage with code default.shape
    And the span is the whole source

  Scenario: A source the pinned frontend cannot parse is invalid input
    Given a source that is not Rego
    When the library admits it
    Then it is rejected at the parse stage with code parse.syntax
    And the disposition is invalid input
    And the span is the whole source

  Scenario: Spacing changes the source map and not the policy
    Given the baseline source and a copy with extra blank lines and comments
    When the library admits both
    Then the two policies and their canonical bytes are equal
    And the two source maps differ
