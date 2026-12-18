# Admission fixture: a literal Rego v1 `if` body that a v0 parser cannot read.
package authz

default allow := false

allow if input.action == "write"
