//! The compile-fail guard's own checks.
//!
//! The parser test is cheap and runs everywhere. The guard test compiles a copy
//! of the repository four times, so it is the slowest test in the binary; it
//! earns that cost by turning the walkers' documented completeness promise into
//! something a future edit cannot quietly break.

use std::{
    path::{Path, PathBuf},
    process::Output,
};

use cap_std::fs::Dir;

use super::{
    PROTECTED,
    SCRATCH,
    Scratch,
    WILDCARD,
    compile,
    discard_previous,
    e0004_sites,
    excerpt,
    restore,
    substitute,
    target_dir,
    uncoloured,
};

/// A diagnostic shaped like the one `rustc` prints for an unhandled variant.
const SAMPLE: &str = "error[E0004]: non-exhaustive patterns: `Expr::Null { .. }` not covered\n \
                      --> tests/admission/inventory/walk.rs:143:9\n  |\n  |                        \
                      ^^^^^^^^^^^^^^^^^^^^ pattern `Expr::Null { .. }` not covered\n\nerror: \
                      could not compile `polean` (test \"admission\") due to 1 previous error\n";

#[test]
fn the_diagnostic_parser_reads_rustc_output() {
    assert_eq!(
        e0004_sites(SAMPLE),
        ["tests/admission/inventory/walk.rs"],
        "the parser names the file the exhaustiveness error points at"
    );
}

#[test]
fn unrelated_errors_are_not_read_as_exhaustiveness_failures() {
    let stderr = "error[E0433]: failed to resolve: use of undeclared crate or module `absent`\n \
                  --> tests/admission/inventory/count.rs:12:9\n";

    assert!(
        e0004_sites(stderr).is_empty(),
        "only the exhaustiveness heading may satisfy the guard"
    );
}

#[test]
fn a_coloured_diagnostic_is_still_read() {
    // The shape CI produces when `CARGO_TERM_COLOR` asks rustc for colour:
    // both the heading and the location arrow are preceded by escapes.
    let stderr = "\u{1b}[1m\u{1b}[91merror[E0004]\u{1b}[0m\u{1b}[1m: non-exhaustive patterns: \
                  `&ExprKind::Null` not covered\u{1b}[0m\n   \u{1b}[1m\u{1b}[94m--> \
                  \u{1b}[0mtests/admission/inventory/count.rs:168:11\n";

    assert_eq!(
        e0004_sites(stderr),
        ["tests/admission/inventory/count.rs"],
        "colour must not hide the report the guard exists to detect"
    );
}

#[test]
fn colour_sequences_are_removed_without_eating_the_text() {
    assert_eq!(
        uncoloured("\u{1b}[1mbold\u{1b}[0m and plain"),
        "bold and plain",
        "only the escape sequences are discarded"
    );
    assert_eq!(
        uncoloured("before \u{1b}Z after"),
        "before  after",
        "an unfamiliar escape does not swallow the rest of the line"
    );
}

#[test]
fn the_protected_matches_stop_the_build_when_a_variant_is_unhandled() {
    let source = repository();
    let target = target_directory();
    let copy = scratch(&source, &target);

    let control = compiled(copy.root(), &target, "the unmodified copy");
    assert!(
        control.status.success(),
        "the unmodified copy must compile, or a later failure proves nothing:\n{}",
        excerpt(&control)
    );

    check_diagnostic_matches(&source, &copy, &target);
    remove_protected_arms(copy.dir());
    let removed = compiled(copy.root(), &target, "the copy without the protected arms");
    assert!(
        !removed.status.success(),
        "an unhandled variant must stop the build:\n{}",
        excerpt(&removed)
    );
    assert_both_files_are_reported(&removed);

    weaken_protected_matches(&source, copy.dir());
    let weakened = compiled(copy.root(), &target, "the copy with catch-all arms");
    assert!(
        weakened.status.success(),
        "a catch-all conceals the missing variant, so the guard must depend on the compiler's \
         exhaustiveness check rather than on an incidental error:\n{}",
        excerpt(&weakened)
    );
}

/// The repository root, as the capability handle the copy is taken from.
fn repository() -> Dir {
    match crate::corpus::root() {
        Ok(root) => root,
        Err(error) => panic!("cannot open the repository: {error}"),
    }
}

/// The build's target directory, as the parent of the scratch copy.
fn target_directory() -> PathBuf {
    match target_dir() {
        Ok(dir) => dir,
        Err(error) => panic!("cannot find the build's target directory: {error}"),
    }
}

/// A fresh copy of the repository beside the target directory.
fn scratch(source: &Dir, target: &Path) -> Scratch {
    match Scratch::create(source, target) {
        Ok(scratch) => scratch,
        Err(error) => panic!("cannot prepare a copy of the repository: {error}"),
    }
}

/// Library errors prevent Cargo reaching the inventory test, so check them separately.
fn check_diagnostic_matches(source: &Dir, copy: &Scratch, target: &Path) {
    const FILE: &str = "src/frontend/diagnostic.rs";
    for arm in [
        "            Self::Parse => \"parse\",\n",
        "            Self::PackageShape => \"package.shape\",\n",
    ] {
        if let Err(error) = substitute(copy.dir(), FILE, arm, "") {
            panic!("cannot remove wire arm: {error}");
        }
    }
    let output = compiled(copy.root(), target, "the incomplete diagnostic tables");
    let sites = e0004_sites(&String::from_utf8_lossy(&output.stderr));
    assert!(
        !output.status.success() && sites == [FILE, FILE],
        "both wire matches must fail exhaustiveness checking: {}",
        excerpt(&output)
    );
    if let Err(error) = restore(source, copy.dir(), FILE) {
        panic!("cannot restore wire arms: {error}");
    }
}

/// Remove every protected arm, so each match must become non-exhaustive.
fn remove_protected_arms(copy: &Dir) {
    for (relative, arm) in PROTECTED {
        if let Err(error) = substitute(copy, relative, arm, "") {
            panic!("cannot remove the protected arm from {relative}: {error}");
        }
    }
}

/// Require the failed build to name every protected file.
fn assert_both_files_are_reported(removed: &Output) {
    let sites = e0004_sites(&String::from_utf8_lossy(&removed.stderr));
    for (relative, _) in PROTECTED {
        assert!(
            sites.iter().any(|site| site == relative),
            "the build must report a non-exhaustive match in {relative}, saw {sites:?}:\n{}",
            excerpt(removed)
        );
    }
}

/// Replace every protected arm with a catch-all, concealing the variant.
fn weaken_protected_matches(source: &Dir, copy: &Dir) {
    for (relative, arm) in PROTECTED {
        if let Err(error) =
            restore(source, copy, relative).and_then(|()| substitute(copy, relative, arm, WILDCARD))
        {
            panic!("cannot weaken the protected match in {relative}: {error}");
        }
    }
}

/// Compile the copy, naming it in any failure to start the build.
fn compiled(root: &Path, target: &Path, phase: &str) -> Output {
    match compile(root, target) {
        Ok(output) => output,
        Err(error) => panic!("cannot build {phase}: {error}"),
    }
}

/// A scratch parent directory, removed when it is dropped.
///
/// The guard's real parent is the build's target directory. These tests must
/// not touch it: a copy created there would be removed by the same `Drop`, but
/// a test that failed midway could leave it for the next run, and a concurrent
/// nextest run would then share the path the guard requires to itself.
struct TempParent {
    /// The directory's absolute path, which `Scratch::create` takes.
    path: PathBuf,
    /// The system temporary root, held open so teardown needs no second
    /// ambient lookup.
    root: Dir,
    /// The directory's name beneath `root`.
    name: String,
    /// The directory, held open for creating the source tree and stale copies.
    dir: Dir,
}

impl TempParent {
    /// Create a uniquely named directory beneath the system temporary root.
    fn new(label: &str) -> Self {
        let base = std::env::temp_dir();
        let root = Dir::open_ambient_dir("/", cap_std::ambient_authority())
            .expect("the filesystem root is readable");
        let relative = base.strip_prefix("/").unwrap_or(&base);
        let holding = root
            .open_dir(relative)
            .expect("the temporary root is readable");
        let name = format!("polean-compile-fail-{label}-{}", std::process::id());
        drop(holding.remove_dir_all(&name));
        holding
            .create_dir(&name)
            .expect("the temporary directory is creatable");
        let dir = holding
            .open_dir(&name)
            .expect("the temporary directory is readable");
        Self {
            path: base.join(&name),
            root: holding,
            name,
            dir,
        }
    }
}

impl Drop for TempParent {
    fn drop(&mut self) {
        // Remove the whole parent, not just the copy's path beneath it. The
        // tests create `source/` beside `compile-fail/`, so removing only
        // `workspace` would leave the temporary root accumulating a directory
        // per run. Both handles may still be open here; unlinking an open
        // directory is well defined on the platforms these tests run on.
        drop(self.root.remove_dir_all(&self.name));
    }
}

/// A source tree holding a single file, to copy from.
fn source_tree(parent: &TempParent, contents: &[u8]) -> Dir {
    parent
        .dir
        .create_dir("source")
        .expect("the source directory is creatable");
    let source = parent
        .dir
        .open_dir("source")
        .expect("the source directory is readable");
    source
        .write("policy.rego", contents)
        .expect("the source file is writable");
    source
}

#[test]
fn a_missing_workspace_is_created() {
    let parent = TempParent::new("missing");
    let source = source_tree(&parent, b"package authz\n");

    let scratch = Scratch::create(&source, &parent.path).expect("the first run creates the copy");

    assert!(
        scratch.root().is_dir(),
        "the copy's root must exist after the first run"
    );
    assert_eq!(
        scratch
            .dir()
            .read("policy.rego")
            .expect("the copy holds the source file"),
        b"package authz\n",
        "the copy must hold the source's contents"
    );
}

#[test]
fn a_stale_workspace_is_discarded_before_the_copy() {
    let parent = TempParent::new("stale");
    let source = source_tree(&parent, b"package authz\n");

    // Seed a previous run's directory with a file the source does not hold.
    parent
        .dir
        .create_dir_all("compile-fail/workspace")
        .expect("the stale copy is creatable");
    let stale = parent
        .dir
        .open_dir("compile-fail/workspace")
        .expect("the stale copy is readable");
    stale
        .write("from-an-interrupted-run", b"stale\n")
        .expect("the stale file is writable");
    drop(stale);

    let scratch = Scratch::create(&source, &parent.path).expect("the stale copy is replaced");

    assert!(
        scratch.dir().metadata("from-an-interrupted-run").is_err(),
        "a file from an interrupted run must not survive into the copy"
    );
    assert_eq!(
        scratch
            .dir()
            .read("policy.rego")
            .expect("the copy holds the source file"),
        b"package authz\n",
        "the copy must hold the source's contents, not the stale ones"
    );
}

#[test]
fn discarding_a_missing_directory_is_not_an_error() {
    let parent = TempParent::new("discard");
    let holding = Dir::open_ambient_dir(&parent.path, cap_std::ambient_authority())
        .expect("the parent is readable");

    let result = discard_previous(&holding, Path::new("compile-fail").join(SCRATCH).as_path());

    assert!(
        result.is_ok(),
        "the first run has no directory to discard, which is ordinary: {result:?}"
    );
}
