# Migration guide: v0.1.0 to v0.2.0

## Who should read this

This guide is for Rust callers upgrading from Polean v0.1.0 to v0.2.0. The
release adds a library API for parsing a Rego module and admitting the
`polean.tenant-write.v0` profile. The crate has not yet been published at
v0.1.0, so this guide records the migration for the planned first release.
Callers that do not use the admission API have no required code changes.

## Impact at a glance

| Priority           | Area                | What to do                                                                  |
| ------------------ | ------------------- | --------------------------------------------------------------------------- |
| Required if called | Module parsing      | Use `polean::frontend::parse_module` when a decoded Polean AST is needed.   |
| Required if called | Profile admission   | Use `polean::frontend::tenant_write::admit` to check profile membership.    |
| Required if called | Result handling     | Handle the result of parsing or admission, or propagate the `Rejection`.    |
| Optional           | Rejection locations | Inspect the byte span and span basis when reporting a rejection location.   |
| Optional           | Admission locations | Call `Admitted::source_map` when reporting locations in an admitted policy. |

_Table 1: Obligations when moving from v0.1.0 to v0.2.0._

## 1. Parse modules through the library API

Call `polean::frontend::parse_module` to parse a `PolicySource` with the pinned
Regorus frontend and decode its AST under Polean's closed tables. Parsing does
not decide whether a module belongs to an admitted profile.

## 2. Admit the supported profile

Call `polean::frontend::tenant_write::admit` for the `polean.tenant-write.v0`
profile. A successful result is an `Admitted` value containing the policy and
its diagnostic `SourceMap`. Admission establishes profile membership only. It
does not prove a model claim, establish source-to-model correspondence, or
establish runtime correspondence.

## 3. Handle the result

Handle or propagate a `Rejection` from either call. To report a location,
inspect its span and span basis. The diagnostic exposes a stage, reason code,
disposition, byte span and span basis, and does not contain submitted source
text. On success, callers can use `Admitted::policy` alone. For locations,
`Admitted::source_map` returns the separate sidecar that maps policy elements
to source spans. It is not part of the canonical policy bytes.

## What does not need to change

Callers that do not parse or admit policies through the new API need no source
changes. The addition does not change the canonical encoding of the existing
policy IR.

## Migration checklist

- [ ] Decide whether the application needs module parsing or profile admission.
- [ ] If it uses either API, handle or propagate rejections.
- [ ] If reporting rejection locations, inspect the span and span basis.
- [ ] If reporting locations from an admitted policy, use
      `Admitted::source_map`.
- [ ] Keep any claims about proofs, translation or runtime agreement separate
      from profile admission.

## Common errors and fixes

No migration-specific compiler or runtime diagnostic is expected from this
additive API. Handle `Rejection` values returned by parsing or admission
according to the application's error-reporting needs.
