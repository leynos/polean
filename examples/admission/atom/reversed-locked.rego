# Admission fixture: the locked comparison with reversed operands.
package authz

import rego.v1

default allow := false

allow if {
    true == input.resource.locked
}
