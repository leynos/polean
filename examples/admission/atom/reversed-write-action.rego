# Admission fixture: the write-action comparison with reversed operands.
package authz

import rego.v1

default allow := false

allow if {
    "write" == input.action
}
