"""Tests for the forbidden-construct scan and proof registration (EP-M3).

The scan is the guard that keeps a proof from becoming vacuous: an `assume`, an
`admit`, or a `verifier::external*` escape would let a proof pass without
proving anything. These tests check that the scan fires on a real occurrence,
stays quiet on identifiers and doc comments that merely spell a forbidden word,
and reports nothing for the committed trees.

They also check that the Makefile's `VERUS_PROOF_FILES`, this script's trees, and
the proofs workflow's path filters name the same entry points and inputs, so a
proof cannot be registered with `make` and left unrun by CI.
"""

from __future__ import annotations

import fnmatch
from pathlib import Path

import verus_control_catalogue as catalogue
import verus_control_scanner as scanner
import pytest

ROOT = Path(__file__).resolve().parents[2]
MAKEFILE = ROOT / "Makefile"
WORKFLOW = ROOT / ".github" / "workflows" / "proofs.yml"


def make_tree(root: Path, relative: Path) -> catalogue.ProofTree:
    """A one-file proof tree rooted at ``root``."""
    return catalogue.ProofTree(
        name="scratch",
        entry=relative,
        sources=(relative.parent,),
    )


def scan_text(tmp_path: Path, text: str) -> list[str]:
    """Scan one scratch proof source and return its findings."""
    source = tmp_path / "proof.rs"
    source.write_text(text, encoding="utf-8")
    return scanner.scan_tree(tmp_path, make_tree(tmp_path, Path("proof.rs")))


def test_a_real_assume_is_reported(tmp_path: Path) -> None:
    """An `assume(false)` in executable position is a finding."""
    findings = scan_text(tmp_path, "fn main() {\n    assume(false);\n}\n")
    assert len(findings) == 1, findings
    assert "assume or admit" in findings[0]


def test_a_scan_reports_the_source_line(tmp_path: Path) -> None:
    """A finding names the relative path and line of the construct."""
    findings = scan_text(tmp_path, "fn main() {\n\n    assume(false);\n}\n")
    assert findings == ["proof.rs:3: assume or admit"], findings


def test_comment_blanking_preserves_line_numbers() -> None:
    """Comments and literals are blanked without shifting the source lines."""
    text = "// assume(false)\nlet marker = \"//\";\n/* nested /* assume(false) */ */\n"
    stripped = scanner.strip_comments(text)

    assert stripped.count("\n") == text.count("\n"), (
        "blanking must preserve the line count"
    )
    assert "assume(false)" not in stripped, "commented construct text must be blanked"
    assert "let marker" in stripped, "source code must remain"


def test_a_commented_assume_is_not_reported(tmp_path: Path) -> None:
    """A doc comment may name a forbidden construct without using it."""
    text = (
        "//! Nothing here is assumed.\n"
        "/// An `assume(false)` would be wrong, so this line is prose.\n"
        "fn main() {}\n"
    )
    assert scan_text(tmp_path, text) == []


def test_a_negated_verus_keep_ghost_is_reported(tmp_path: Path) -> None:
    """The exact negated flag is a forbidden construct."""
    findings = scan_text(tmp_path, "#[cfg(not(verus_keep_ghost))]\nfn body() {}\n")
    assert len(findings) == 1, findings
    assert "negated verus_keep_ghost" in findings[0]


def test_a_prefixed_verus_keep_ghost_flag_is_not_reported(tmp_path: Path) -> None:
    """A longer flag name must not match the exact negated flag."""
    text = "#[cfg(not(verus_keep_ghost_helpers))]\nfn body() {}\n"
    assert scan_text(tmp_path, text) == []


@pytest.mark.parametrize(
    "identifier",
    ["axiom_code_spec", "axiom_findings_empty_iff"],
    ids=str,
)
def test_identifiers_that_merely_spell_a_forbidden_word_are_not_reported(
    tmp_path: Path, identifier: str
) -> None:
    """An `axiom_`-prefixed identifier is not an `axiom fn` declaration."""
    assert scan_text(tmp_path, f"fn {identifier}() {{}}\n") == []


def test_a_comment_marker_inside_a_string_does_not_hide_a_construct(
    tmp_path: Path,
) -> None:
    """A `//` inside a string is not a comment, so the code after it is scanned."""
    text = 'fn body() {\n    let marker = "//"; assume(false);\n}\n'
    findings = scan_text(tmp_path, text)
    assert len(findings) == 1, findings
    assert "assume or admit" in findings[0]


def test_a_quote_in_a_character_literal_does_not_open_a_string(
    tmp_path: Path,
) -> None:
    """A `'"'` character literal must not blank the code that follows it."""
    text = "fn body() {\n    let quote = '\"'; assume(false);\n}\n"
    findings = scan_text(tmp_path, text)
    assert len(findings) == 1, findings
    assert "assume or admit" in findings[0]


def test_a_raw_string_is_not_code(tmp_path: Path) -> None:
    """A forbidden word inside a raw string is text, not a construct."""
    text = 'fn body() {\n    let marker = r#"// assume(false)"#;\n}\n'
    assert scan_text(tmp_path, text) == []


def test_a_block_comment_between_tokens_does_not_hide_a_construct(
    tmp_path: Path,
) -> None:
    """The comment is blanked to spaces, so `\\s*` still bridges the gap."""
    findings = scan_text(tmp_path, "assume/* why */(false);\n")
    assert len(findings) == 1, findings
    assert "assume or admit" in findings[0]


def test_a_block_comment_hides_its_contents(tmp_path: Path) -> None:
    """A forbidden word inside a block comment is text, and blocks nest."""
    text = "/* outer /* inner */ assume(false) */\nfn body() {}\n"
    assert scan_text(tmp_path, text) == []


def test_a_construct_after_a_block_comment_is_reported(tmp_path: Path) -> None:
    """Closing a block comment returns the scanner to code."""
    findings = scan_text(tmp_path, "/* note */ assume(false);\n")
    assert len(findings) == 1, findings


def test_a_verifier_external_escape_is_reported(tmp_path: Path) -> None:
    """`#[verifier::external_body]` moves a body outside the kernel."""
    text = "#[verifier::external_body]\nfn body() {}\n"
    findings = scan_text(tmp_path, text)
    assert len(findings) == 1, findings
    assert "verifier external escape" in findings[0]


def test_an_uninterpreted_declaration_is_reported(tmp_path: Path) -> None:
    """An `uninterp spec fn` asserts a property with neither a body nor a
    proof, so the scan must reject it."""
    text = "pub uninterp spec fn magic(x: int) -> bool;\n"
    findings = scan_text(tmp_path, text)
    assert len(findings) == 1, findings
    assert "uninterpreted declaration" in findings[0], findings[0]


def test_an_uninterpreted_identifier_is_not_a_declaration(
    tmp_path: Path,
) -> None:
    """A local named `uninterpreted` is not a declaration modifier."""
    text = "fn body() {\n    let uninterpreted = 1;\n}\n"
    assert scan_text(tmp_path, text) == []


@pytest.mark.parametrize(
    ("label", "positive", "negative"),
    [
        ("assume_specification", "assume_specification[ f ](x);", "assume_specification_count"),
        ("assume_new", "let x = assume_new::<T>();", "assume_new_count"),
        (
            "exec_allows_no_decreases_clause",
            "#[verifier::exec_allows_no_decreases_clause]",
            "exec_allows_no_decreases_clause_count",
        ),
        ("axiom fn", "pub axiom fn magic(x: int) -> bool;", "axiom_count"),
    ],
    ids=["assume_specification", "assume_new", "exec_allows", "axiom_fn"],
)
def test_each_forbidden_construct_pattern_is_reported(
    tmp_path: Path, label: str, positive: str, negative: str
) -> None:
    """Each scanner pattern fires on its construct and ignores a longer name."""
    for name, text, expected in (
        ("positive", positive + "\n", [label]),
        ("negative", f"fn body() {{\n    let {negative} = 1;\n}}\n", []),
    ):
        root = tmp_path / name
        root.mkdir()
        (root / "proof.rs").write_text(text, encoding="utf-8")
        findings = scanner.scan_tree(root, make_tree(root, Path("proof.rs")))
        assert [item.split(": ", 1)[1] for item in findings] == expected, findings


def test_every_committed_proof_tree_is_free_of_forbidden_constructs() -> None:
    """The committed proofs use no escape hatch."""
    assert scanner.scan_trees(ROOT, catalogue.TREES) == []


def test_the_makefile_and_the_script_name_the_same_entry_points() -> None:
    """`make verus-proof` runs exactly the trees the controls know about."""
    declared = None
    for line in MAKEFILE.read_text(encoding="utf-8").splitlines():
        if line.startswith("VERUS_PROOF_FILES"):
            declared = line.split("?=", 1)[1].split()
            break

    assert declared is not None, "VERUS_PROOF_FILES is not declared"
    assert set(declared) == {str(tree.entry) for tree in catalogue.TREES}


def path_filters(event: str) -> list[str]:
    """The `paths:` patterns of one event in the proofs workflow."""
    filters: list[str] = []
    current = ""
    collecting = False
    for raw in WORKFLOW.read_text(encoding="utf-8").splitlines():
        stripped = raw.strip()
        if raw.startswith("  ") and not raw.startswith("   ") and stripped.endswith(":"):
            current = stripped[:-1]
            collecting = False
        elif current == event and stripped == "paths:":
            collecting = True
        elif collecting and stripped.startswith("- '"):
            filters.append(stripped[3:-1])
        elif collecting and stripped and not stripped.startswith("#"):
            collecting = False
    return filters


@pytest.mark.parametrize("event", ["pull_request", "push"])
def test_every_proof_input_is_covered_by_the_path_filters(event: str) -> None:
    """A change to any proof input triggers the workflow for `event`."""
    patterns = path_filters(event)
    assert patterns, f"no path filters found for {event}"

    for tree in catalogue.TREES:
        required = [str(tree.entry)]
        for source in tree.sources:
            required.extend(
                str(path.relative_to(ROOT))
                for path in sorted((ROOT / source).rglob("*.rs"))
            )
        for path in required:
            assert any(fnmatch.fnmatch(path, pattern) for pattern in patterns), (
                f"{path} is not matched by any {event} path filter"
            )


@pytest.mark.parametrize("event", ["pull_request", "push"])
def test_the_verus_controls_modules_are_covered_by_the_path_filters(
    event: str,
) -> None:
    """A change to any control unit or its parser triggers the gate."""
    patterns = path_filters(event)
    assert patterns, f"no path filters found for {event}"

    for path in (
        "scripts/check_verus_controls.py",
        "scripts/verus_diagnostics.py",
        "scripts/verus_control_catalogue.py",
        "scripts/verus_control_runner.py",
        "scripts/verus_control_scanner.py",
    ):
        assert any(fnmatch.fnmatch(path, pattern) for pattern in patterns), (
            f"{path} is not matched by any {event} path filter"
        )
