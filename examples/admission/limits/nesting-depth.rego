# Admission fixture: an expression nested deeper than the frontend's 32-level limit.
package authz

import rego.v1

default allow := false

allow if {
    (((((((((((((((((((((((((((((((((input.action))))))))))))))))))))))))))))))))) == "write"
}
