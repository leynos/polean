//! The deterministic proptest runner shared by the property suites.
//!
//! Each property owns a regression file beside this module so a shrunk failing
//! case replays before fresh generation, and the fixed `ChaCha` seed makes a
//! run reproducible.

use proptest::test_runner::{Config, FileFailurePersistence, RngAlgorithm, TestRng, TestRunner};

/// How many generated cases a property checks by default.
pub(super) const CASES: u32 = 64;

/// A shrinking runner with a fixed seed and explicit regression persistence.
pub(super) fn runner(cases: u32, regressions: &'static str) -> TestRunner {
    let config = Config {
        cases,
        failure_persistence: Some(Box::new(FileFailurePersistence::Direct(regressions))),
        ..Config::default()
    };
    TestRunner::new_with_rng(config, TestRng::deterministic_rng(RngAlgorithm::ChaCha))
}
