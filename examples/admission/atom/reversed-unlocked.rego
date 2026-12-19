# Admission fixture: the unlocked comparison with reversed operands.
package authz

import rego.v1

default allow := false

allow if {
    false == input.resource.locked
}
