# Admission fixture: the admin-role comparison with reversed operands.
package authz

import rego.v1

default allow := false

allow if {
    "admin" == input.subject.role
}
