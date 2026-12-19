# Admission fixture: the owns-resource comparison with reversed operands.
package authz

import rego.v1

default allow := false

allow if {
    input.resource.owner == input.subject.id
}
