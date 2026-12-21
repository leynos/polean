//! The manifest contract for the production Regorus dependency.
//!
//! `regorus` is the parser `polean` runs on attacker-chosen bytes, so its
//! manifest entry is part of the trust boundary: it is a production
//! dependency at the exact pin with only the `ast` and `std` features. This
//! test uses Python 3.11+ for TOML decoding without a new Cargo dependency.

use std::process::Command;

use crate::{ambient, support::repository_path};

/// The manifest text, or a panic naming the path.
fn manifest() -> String {
    let path = repository_path("Cargo.toml");
    match ambient::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => panic!("{} must be readable: {error}", path.display()),
    }
}

/// Decode complete documents so escaped keys, dotted keys and subtables
/// have the same meaning. A parser failure must never count as a rejection.
const CHECK: &str = r#"
import sys
import tomllib

manifest = tomllib.loads(sys.argv[1])
expected = {"version": "=0.13.0", "default-features": False, "features": ["ast", "std"]}
production = manifest.get("dependencies", {}).get("regorus")
if production != expected or production["default-features"] is not False:
    print("unexpected production declaration:", production)

for scope in (manifest, *manifest.get("target", {}).values()):
    for key in ("dev-dependencies", "dev_dependencies"):
        for name, spec in scope.get(key, {}).items():
            if name == "regorus" or (isinstance(spec, dict) and spec.get("package") == "regorus"):
                print("regorus must not remain a dev-dependency")
"#;

/// Return contract violations separately from interpreter and parsing errors.
fn faults(text: &str) -> String {
    let output = match Command::new("python3")
        .args(["-I", "-c", CHECK, text])
        .output()
    {
        Ok(output) => output,
        Err(error) => panic!("cannot run python3: {error}"),
    };
    assert!(
        output.status.success(),
        "manifest check failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn regorus_is_a_production_dependency_with_only_ast_and_std_features() {
    let found = faults(&manifest());
    assert!(
        found.is_empty(),
        "the Regorus manifest contract is violated: {found:?}"
    );
}

#[test]
fn prohibited_regorus_dev_dependencies_are_rejected() {
    let text = r#"[dependencies]
regorus = { version = "=0.13.0", default-features = false, features = ["ast", "std"] }"#;
    assert_eq!(faults(text), "", "the production-only control must pass");
    for prohibited in [
        "\n[dev-dependencies]\nregorus = { version = \"=0.13.0\" }\n",
        "\n[dev-dependencies.regorus]\nversion = \"=0.13.0\"\n",
        "\n[dev-dependencies] # parser test dependency\nregorus = { version = \"=0.13.0\" }\n",
        "\n[dev-dependencies.regorus] # parser test dependency\nversion = \"=0.13.0\"\n",
        "\n[dev-dependencies]\n'regorus' = { version = \"=0.13.0\" }\n",
        "\n[dev-dependencies]\n\"regorus\" = { version = \"=0.13.0\" }\n",
        "\n[dev-dependencies]\nregorus.version = \"=0.13.0\"\n",
        "\n[dev-dependencies]\n\"regorus\".version = \"=0.13.0\"\n",
        "\n[dev-dependencies . regorus]\nversion = \"=0.13.0\"\n",
        "\n[dev-dependencies . \"regorus\"]\nversion = \"=0.13.0\"\n",
        "\n[dev-dependencies.'regorus'] # parser test dependency\nversion = \"=0.13.0\"\n",
        r#"
[dev-dependencies]
"rego\u0072us" = "=0.13.0""#,
        r#"
[dev-dependencies."rego\u0072us"]
version = "=0.13.0""#,
        r#"
[target.'cfg(unix)'.dev-dependencies]
regorus = "=0.13.0""#,
        r#"
[target.'cfg(unix)'.dev-dependencies.regorus]
version = "=0.13.0""#,
        r#"
[dev-dependencies]
alias = { package = "regorus", version = "=0.13.0" }"#,
    ] {
        let found = faults(&format!("{text}{prohibited}"));
        assert!(
            found.trim() == "regorus must not remain a dev-dependency",
            "the prohibited dependency must be reported: {found:?}"
        );
    }
}
