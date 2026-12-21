//! Integration checks for the crate's project identity and status.

/// `project_name` in a constant context.
///
/// Assigning the call to a `const` requires the compiler to evaluate it during
/// compilation, so making `project_name` non-`const` breaks the build rather
/// than escaping attention until a test run.
const PROJECT_NAME_AT_COMPILE_TIME: &str = polean::project_name();

/// `STATUS` in a constant context, for the same reason.
const STATUS_AT_COMPILE_TIME: &str = polean::STATUS;

/// Check that the crate reports its project identity and status.
#[test]
fn crate_identifies_the_project() {
    assert_eq!(polean::project_name(), "Polean", "project identity");
    assert_eq!(
        polean::STATUS,
        "admission frontend",
        "implementation status"
    );
}

/// Check that both values remain usable where a constant is required.
#[test]
fn crate_api_evaluates_in_a_constant_context() {
    assert_eq!(
        PROJECT_NAME_AT_COMPILE_TIME, "Polean",
        "compile-time project identity"
    );
    assert_eq!(
        STATUS_AT_COMPILE_TIME, "admission frontend",
        "compile-time implementation status"
    );
}
