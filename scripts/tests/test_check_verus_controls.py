"""Tests for the Verus negative controls that `make verus` runs (EP-M5).

No test runs Verus or Cargo. The controls' anchors are checked against the
tracked proof sources, so an edit that moves the code a control describes fails
here rather than turning the control into a silent no-op. The orchestration is
exercised by replacing the verifier run with a stub.
"""

from __future__ import annotations

import subprocess
from pathlib import Path

import check_verus_controls as cli
import verus_control_catalogue as catalogue
import verus_control_runner as runner
import pytest
import verus_diagnostics as diagnostics_module

ROOT = Path(__file__).resolve().parents[2]

def _declaration_line(scratch: Path, obligation: str) -> str | None:
    """The `path:line:column` of the declaration of `obligation` under scratch."""
    for candidate in sorted(scratch.rglob("*.rs")):
        text = candidate.read_text(encoding="utf-8")
        for match in diagnostics_module.TOKEN.finditer(text):
            if match.group("name") == obligation:
                number = text.count("\n", 0, match.start()) + 1
                return f"{candidate.relative_to(scratch).as_posix()}:{number}:1"
    return None


def _located_line(scratch: Path, control: catalogue.Control) -> str:
    """A `  --> path:line:col` line pointing at the control's obligation."""
    location = _declaration_line(scratch, control.obligation)
    if location is None:
        raise AssertionError(
            f"{control.obligation!r} is not declared in the staged tree for "
            f"{control.name}"
        )
    return f"  --> {location}\n"


def completed(
    returncode: int, stdout: str = "", stderr: str = ""
) -> subprocess.CompletedProcess[str]:
    """A finished verifier run with the given output."""
    return subprocess.CompletedProcess([], returncode, stdout, stderr)


@pytest.mark.parametrize("control", catalogue.CONTROLS, ids=lambda c: c.name)
def test_every_anchor_occurs_exactly_once_in_the_tracked_source(
    control: catalogue.Control,
) -> None:
    """The control describes the source as it is committed."""
    source = (ROOT / control.path).read_text(encoding="utf-8")
    for edit in runner.control_edits(control):
        assert source.count(edit.anchor) == 1, (
            f"control {control.name} must name exactly one anchor in {control.path}"
        )


@pytest.mark.parametrize("control", catalogue.CONTROLS, ids=lambda c: c.name)
def test_every_control_changes_the_source(control: catalogue.Control) -> None:
    """The edit is a real change, not a rewrite to the same text."""
    for edit in runner.control_edits(control):
        assert edit.anchor != edit.replacement, (
            f"control {control.name} must change the source"
        )


def test_apply_control_applies_every_edit_together(tmp_path: Path) -> None:
    """A co-bug control flips both arms of the specification in one run."""
    control = next(
        control
        for control in catalogue.CONTROLS
        if control.name == "unlocked-cobug-both-evaluators"
    )
    path = tmp_path / control.path
    path.parent.mkdir(parents=True)
    path.write_text((ROOT / control.path).read_text(encoding="utf-8"), encoding="utf-8")

    changed = runner.apply_control(tmp_path, control)

    for edit in runner.control_edits(control):
        assert edit.replacement in changed, "every edit's replacement is written"
        assert edit.anchor not in changed, "every edit's anchor is replaced"


@pytest.mark.parametrize("control", catalogue.CONTROLS, ids=lambda c: c.name)
def test_every_control_expects_a_named_obligation(control: catalogue.Control) -> None:
    """A rejection must name the proof item the control targets."""
    assert control.expects, f"control {control.name} must expect an obligation"
    assert all(name.strip() == name and name for name in control.expects), (
        f"control {control.name} must name its obligations without stray space"
    )


def test_the_controls_cover_both_kinds() -> None:
    """Both body and specification defects are represented."""
    assert {control.kind for control in catalogue.CONTROLS} == {"body", "spec"}, (
        "the controls must cover both body and specification defects"
    )


def test_apply_control_replaces_the_anchor(tmp_path: Path) -> None:
    """A staged control writes the replacement text."""
    control = catalogue.CONTROLS[0]
    path = tmp_path / control.path
    path.parent.mkdir(parents=True)
    path.write_text(f"before\n{control.anchor}after\n", encoding="utf-8")
    changed = runner.apply_control(tmp_path, control)
    assert control.replacement in changed, "the replacement must be written"
    assert control.anchor not in changed, "the anchor must be replaced"


def test_apply_control_rejects_a_missing_anchor(tmp_path: Path) -> None:
    """A drifted source fails closed instead of replacing nothing."""
    control = catalogue.CONTROLS[0]
    path = tmp_path / control.path
    path.parent.mkdir(parents=True)
    path.write_text("unrelated text\n", encoding="utf-8")
    with pytest.raises(runner.ControlError, match="found 0"):
        runner.apply_control(tmp_path, control)


def test_apply_control_rejects_an_ambiguous_anchor(tmp_path: Path) -> None:
    """An edit that would not be the bounded change the control claims fails."""
    control = catalogue.CONTROLS[0]
    path = tmp_path / control.path
    path.parent.mkdir(parents=True)
    path.write_text(control.anchor * 2, encoding="utf-8")
    with pytest.raises(runner.ControlError, match="found 2"):
        runner.apply_control(tmp_path, control)


def test_apply_control_rejects_a_missing_file(tmp_path: Path) -> None:
    """A control whose file is absent is a setup failure."""
    with pytest.raises(runner.ControlError, match="cannot read"):
        runner.apply_control(tmp_path, catalogue.CONTROLS[0])


def test_results_parses_the_summary() -> None:
    """The verified and error counts come from Verus's own summary."""
    output = "note: x\nverification results:: 59 verified, 0 errors\n"
    assert runner.results(output) == (59, 0), "the summary's counts must be read"


def test_results_is_none_without_a_summary() -> None:
    """An unrecognized output is not mistaken for a clean run."""
    assert runner.results("killed before verification\n") is None, (
        "output without a summary must not read as a pass"
    )


def test_require_baseline_accepts_a_clean_run() -> None:
    """A zero-error baseline is the precondition for every control."""
    runner.require_baseline(
        completed(0, "verification results:: 59 verified, 0 errors\n")
    )


def test_require_baseline_rejects_an_erroring_run() -> None:
    """A broken baseline would make every control meaningless."""
    with pytest.raises(runner.ControlError, match="did not verify"):
        runner.require_baseline(
            completed(0, "verification results:: 58 verified, 1 errors\n")
        )


def test_require_baseline_rejects_a_missing_summary() -> None:
    """A run that never reported a summary is not a pass."""
    with pytest.raises(runner.ControlError, match="did not verify"):
        runner.require_baseline(completed(1, "error: cannot find crate\n"))


def _staged_with(tmp_path: Path, text: str) -> Path:
    """Write one staged source file and return its directory root."""
    path = tmp_path / "verus" / "lemmas.rs"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")
    return tmp_path


def test_require_rejection_accepts_a_failure_at_the_obligation(
    tmp_path: Path,
) -> None:
    """A located diagnostic inside the named obligation is the expected evidence."""
    control = catalogue.CONTROLS[0]
    source = f"pub proof fn {control.obligation}(x: int)\n    ensures x == 1,\n{{\n}}\n"
    scratch = _staged_with(tmp_path, source)
    evidence = " ".join(control.expects)
    obligation = runner.require_rejection(
        control,
        completed(
            1,
            f"error: {evidence}\n  --> verus/lemmas.rs:2:9\n",
            "verification results:: 58 verified, 1 errors\n",
        ),
        scratch,
    )
    assert obligation == (
        f"{' + '.join(control.expects)} at verus/lemmas.rs:2:9 in {control.obligation}"
    ), "the evidence line names every expected obligation, its location and function"


def test_require_rejection_rejects_a_failure_in_another_obligation(
    tmp_path: Path,
) -> None:
    """A located failure in a different function does not attribute the control."""
    control = catalogue.CONTROLS[0]
    source = "pub proof fn some_other_lemma(x: int)\n    ensures x == 1,\n{\n}\n"
    scratch = _staged_with(tmp_path, source)
    evidence = " ".join(control.expects)
    with pytest.raises(runner.ControlError, match="no located diagnostic at"):
        runner.require_rejection(
            control,
            completed(
                1,
                f"error: {evidence}\n  --> verus/lemmas.rs:2:9\n",
                "verification results:: 58 verified, 1 errors\n",
            ),
            scratch,
        )


def test_require_rejection_reports_an_unreadable_staged_source(
    tmp_path: Path,
) -> None:
    """An unreadable staged file names the read failure, not a mismatch."""
    control = catalogue.CONTROLS[0]
    scratch = tmp_path
    evidence = " ".join(control.expects)
    with pytest.raises(runner.ControlError, match="cannot read staged source"):
        runner.require_rejection(
            control,
            completed(
                1,
                f"error: {evidence}\n  --> verus/absent.rs:2:9\n",
                "verification results:: 58 verified, 1 errors\n",
            ),
            scratch,
        )


def test_require_rejection_rejects_expectations_split_across_diagnostics(
    tmp_path: Path,
) -> None:
    """Two diagnostics that each hold one expectation do not attribute the control."""
    control = next(
        control
        for control in catalogue.CONTROLS
        if len(control.expects) > 1 and control.expects[0] != control.expects[1]
    )
    scattered = "".join(
        f"error: {expected}\n  --> verus/lemmas.rs:1:1\n" for expected in control.expects
    )
    scratch = _staged_with(
        tmp_path, f"pub proof fn {control.obligation}() {{}}\n"
    )
    with pytest.raises(runner.ControlError, match="located diagnostic"):
        runner.require_rejection(
            control,
            completed(
                1,
                f"{scattered}verification results:: 58 verified, 1 errors\n",
            ),
            scratch,
        )


def test_diagnostics_split_on_each_error_block() -> None:
    """Every diagnostic begins at its own `error:` line and keeps its location."""
    output = (
        "error: postcondition not satisfied\n"
        "  --> verus/lemmas.rs:32:13\n"
        "\n"
        "error: assertion failed\n"
        "  --> verus/witnesses.rs:55:12\n"
        "\n"
        "verification results:: 22 verified, 4 errors\n"
    )
    blocks = diagnostics_module.diagnostics(output)
    assert len(blocks) == 2, "the summary is not a diagnostic"
    assert "postcondition not satisfied" in blocks[0], "the first block keeps its kind"
    assert "verus/lemmas.rs:32:13" in blocks[0], "the first block keeps its location"
    assert "assertion failed" in blocks[1], "the second block keeps its kind"


def test_diagnostics_end_an_error_before_a_standalone_warning() -> None:
    """A located warning after an unlocated error is not part of that error."""
    output = (
        "error: postcondition not satisfied\n"
        "\n"
        "warning: unused variable\n"
        "  --> verus/lemmas.rs:10:5\n"
        "\n"
        "verification results:: 22 verified, 1 errors\n"
    )
    blocks = diagnostics_module.diagnostics(output)
    assert len(blocks) == 1, "the warning is not an error record"
    assert "verus/lemmas.rs:10:5" not in blocks[0], (
        "a warning's location must not attach to the error before it"
    )


def test_enclosing_function_ignores_declarations_in_comments_and_strings(
    tmp_path: Path,
) -> None:
    """Example declarations in comments or literals are not the enclosing function."""
    source = (
        "pub proof fn real() {\n"
        "    /*\n"
        "fn fake_comment() {}\n"
        "    */\n"
        '    let literal = r#"\n'
        "fn fake_string() {}\n"
        '"#;\n'
        "    let value = 1;\n"
        "}\n"
    )
    scratch = _staged_with(tmp_path, source)
    line = source.splitlines().index("    let value = 1;") + 1

    assert diagnostics_module.enclosing_function(
        scratch, f"verus/lemmas.rs:{line}:5"
    ) == "real", "the real declaration precedes the interior diagnostic"


def test_enclosing_function_keeps_a_real_declaration_before_a_diagnostic(
    tmp_path: Path,
) -> None:
    """A real declaration still resolves an interior diagnostic."""
    scratch = _staged_with(
        tmp_path, "pub proof fn target()\n    ensures true,\n{\n}\n"
    )

    assert diagnostics_module.enclosing_function(
        scratch, "verus/lemmas.rs:2:5"
    ) == "target", "the declaration line and its interior resolve to target"


def test_enclosing_function_resolves_supported_declaration_forms(
    tmp_path: Path,
) -> None:
    """Broadcast, closed, unsafe and split declarations resolve to their own name."""
    source = (
        "pub proof fn before() {}\n"
        "pub broadcast proof fn b() {\n    let x = 1;\n}\n"
        "pub closed spec fn c() {\n    let y = 1;\n}\n"
        "pub unsafe fn u() {\n    let z = 1;\n}\n"
        "pub proof fn\nsplit() {\n    let w = 1;\n}\n"
    )
    scratch = _staged_with(tmp_path, source)
    lines = source.splitlines()
    cases = (("x = 1", "b"), ("y = 1", "c"), ("z = 1", "u"), ("w = 1", "split"))
    for marker, expected in cases:
        line = next(i for i, text in enumerate(lines, 1) if marker in text)
        assert diagnostics_module.enclosing_function(
            scratch, f"verus/lemmas.rs:{line}:5"
        ) == expected, f"{marker} resolves to {expected}"


def test_enclosing_function_rejects_an_unknown_declaration_form(
    tmp_path: Path,
) -> None:
    """A declaration form the resolver cannot name fails closed."""
    source = "pub default fn specialised() {\n    let value = 1;\n}\n"
    scratch = _staged_with(tmp_path, source)
    with pytest.raises(diagnostics_module.ControlError, match="specialised"):
        diagnostics_module.enclosing_function(scratch, "verus/lemmas.rs:2:5")


def test_require_rejection_rejects_a_split_declaration(tmp_path: Path) -> None:
    """An error in a split declaration is not attributed to the preceding one."""
    control = catalogue.CONTROLS[0]
    source = (
        f"pub proof fn {control.obligation}() {{}}\n\n"
        "pub proof fn\nother()\n    ensures false,\n{}\n"
    )
    scratch = _staged_with(tmp_path, source)
    evidence = " ".join(control.expects)
    output = (
        f"error: {evidence}\n  --> verus/lemmas.rs:5:5\n"
        "verification results:: 58 verified, 1 errors\n"
    )
    with pytest.raises(runner.ControlError, match="no located diagnostic at"):
        runner.require_rejection(control, completed(1, output), scratch)


def test_require_rejection_ignores_a_located_warning_after_an_unlocated_error(
    tmp_path: Path,
) -> None:
    """A standalone warning cannot attribute a control to an obligation."""
    control = next(
        control
        for control in catalogue.CONTROLS
        if control.obligation == "skip_comment"
    )
    source = "pub proof fn skip_comment() {\n}\n"
    scratch = _staged_with(tmp_path, source)
    evidence = " ".join(control.expects)
    output = (
        f"error: {evidence}\n"
        "\n"
        "warning: unused variable\n"
        "  --> verus/lemmas.rs:1:1\n"
        "verification results:: 58 verified, 1 errors\n"
    )
    with pytest.raises(runner.ControlError, match="no diagnostic named a source"):
        runner.require_rejection(control, completed(1, output), scratch)


def test_require_rejection_rejects_an_accepted_defect(tmp_path: Path) -> None:
    """A verifier that accepts the defect proves nothing about sensitivity."""
    control = catalogue.CONTROLS[0]
    with pytest.raises(runner.ControlError, match="accepted the defect"):
        runner.require_rejection(
            control,
            completed(0, "verification results:: 59 verified, 0 errors\n"),
            tmp_path,
        )


def test_require_rejection_rejects_an_unrelated_failure(tmp_path: Path) -> None:
    """A failure elsewhere does not show the control reached its obligation."""
    control = catalogue.CONTROLS[0]
    with pytest.raises(runner.ControlError, match="output lacks"):
        runner.require_rejection(
            control, completed(1, "error: something else failed\n"), tmp_path
        )


def test_require_rejection_rejects_a_run_without_an_error(tmp_path: Path) -> None:
    """A non-zero exit with no error message is a tool failure, not a verdict."""
    control = catalogue.CONTROLS[0]
    with pytest.raises(runner.ControlError, match="without reporting an error"):
        runner.require_rejection(
            control, completed(101, "interrupted\n"), tmp_path
        )


def test_check_runs_each_tree_baseline_before_its_controls(tmp_path: Path) -> None:
    """Each control runs on a tree restored to that tree's baseline text."""
    snapshots: list[tuple[Path, dict[str, str]]] = []
    seen: dict[Path, int] = {}
    tree_controls: list[catalogue.Control] = []

    def fake_run(
        _verus: Path, _z3: Path, scratch: Path, entry: Path
    ) -> subprocess.CompletedProcess[str]:
        """Record the staged files, then report the verifier's verdict."""
        tree = next(tree for tree in catalogue.TREES if tree.entry == entry)
        tree_controls.clear()
        tree_controls.extend(
            control for control in catalogue.CONTROLS if control.tree == tree
        )
        paths = {
            control.path for control in catalogue.CONTROLS if control.tree == tree
        }
        snapshots.append(
            (
                entry,
                {
                    path.as_posix(): (scratch / path).read_text(encoding="utf-8")
                    for path in paths
                },
            )
        )
        seen[entry] = seen.get(entry, 0) + 1
        if seen[entry] == 1:
            return completed(0, "verification results:: 59 verified, 0 errors\n")
        # Report the control under test at its own obligation, so attribution
        # succeeds exactly as a real located diagnostic would.
        control = tree_controls[seen[entry] - 2]
        evidence = " ".join(control.expects)
        where = _located_line(scratch, control)
        return completed(
            1,
            f"error: rejected {evidence}\n{where}"
            "verification results:: 58 verified, 1 errors\n",
        )

    lines = runner.check(
        ROOT,
        catalogue.TREES,
        catalogue.CONTROLS,
        tmp_path / "verus",
        tmp_path / "z3",
        runner=fake_run,
    )
    assert len(lines) == len(catalogue.CONTROLS), "one evidence line per control"
    assert len(snapshots) == len(catalogue.CONTROLS) + len(catalogue.TREES), (
        "each tree's baseline runs once before its controls"
    )
    for tree in catalogue.TREES:
        tree_controls = [
            control for control in catalogue.CONTROLS if control.tree == tree
        ]
        tree_snapshots = [
            snapshot for entry, snapshot in snapshots if entry == tree.entry
        ]
        baseline = tree_snapshots[0]
        for control, snapshot in zip(tree_controls, tree_snapshots[1:], strict=True):
            changed = {
                path: text for path, text in snapshot.items() if text != baseline[path]
            }
            own = control.path.as_posix()
            assert set(changed) == {own}, (
                f"control {control.name} must change only {own} from the baseline"
            )
            assert control.replacement in changed[own], (
                f"control {control.name} must write its replacement to {own}"
            )
    assert lines[0].startswith("body:"), "the first evidence line names a body control"


def test_check_accepts_a_supplied_tree_and_its_controls(tmp_path: Path) -> None:
    """A caller can check a tree and a control set this module does not configure."""
    tree = catalogue.ProofTree(
        name="supplied",
        entry=catalogue.PROOF_DIR / "audit_settlement.rs",
        sources=(catalogue.PROOF_DIR, catalogue.SETTLEMENT_DIR),
    )
    template = next(
        control for control in catalogue.CONTROLS if control.tree == catalogue.SETTLEMENT
    )
    control = catalogue.Control(
        tree=tree,
        kind=template.kind,
        name=f"supplied-{template.name}",
        path=template.path,
        anchor=template.anchor,
        replacement=template.replacement,
        expects=template.expects,
        obligation=template.obligation,
    )
    runs: list[Path] = []

    def fake_run(
        _verus: Path, _z3: Path, scratch: Path, entry: Path
    ) -> subprocess.CompletedProcess[str]:
        """Accept the baseline, then reject the mutation at its obligation."""
        runs.append(entry)
        if len(runs) == 1:
            return completed(0, "verification results:: 64 verified, 0 errors\n")
        where = _located_line(scratch, control)
        return completed(1, f"error: {' '.join(control.expects)}\n{where}")

    lines = runner.check(
        ROOT,
        (tree,),
        (control,),
        tmp_path / "verus",
        tmp_path / "z3",
        runner=fake_run,
    )
    assert runs == [tree.entry, tree.entry], "the baseline runs before the control"
    assert len(lines) == 1, "one evidence line per supplied control"
    assert lines[0].startswith(f"{control.kind}:{control.name}:")


def test_check_applies_controls_to_the_verified_snapshot(tmp_path: Path) -> None:
    """A concurrent edit to the live checkout cannot enter a control's input."""
    source_root = tmp_path / "source"
    source_file = source_root / "proof" / "main.rs"
    source_file.parent.mkdir(parents=True)
    baseline = "pub proof fn target() {\n    let value = 1;\n}\n"
    source_file.write_text(baseline, encoding="utf-8")
    tree = catalogue.ProofTree(
        name="snapshot",
        entry=Path("proof/main.rs"),
        sources=(Path("proof"),),
    )
    control = catalogue.Control(
        tree=tree,
        kind="body",
        name="snapshot-control",
        path=Path("proof/main.rs"),
        anchor="let value = 1;",
        replacement="let value = 2;",
        expects=("let value = 2;",),
        obligation="target",
    )
    snapshots: list[str] = []

    def fake_run(
        _verus: Path, _z3: Path, scratch: Path, _entry: Path
    ) -> subprocess.CompletedProcess[str]:
        """Record the staged input, edit the live source once, then reject."""
        snapshots.append((scratch / control.path).read_text(encoding="utf-8"))
        if len(snapshots) == 1:
            source_file.write_text(
                f"{baseline}// concurrent live edit\n", encoding="utf-8"
            )
            return completed(0, "verification results:: 1 verified, 0 errors\n")
        return completed(
            1,
            "error: rejected let value = 2;\n"
            "  --> proof/main.rs:1:1\n"
            "verification results:: 0 verified, 1 errors\n",
        )

    lines = runner.check(
        source_root,
        (tree,),
        (control,),
        tmp_path / "verus",
        tmp_path / "z3",
        runner=fake_run,
    )
    assert len(lines) == 1, "one evidence line per control"
    assert snapshots[0] == baseline, "the baseline sees the staged source"
    assert control.replacement in snapshots[1], "the staged control is applied"
    assert "concurrent live edit" not in snapshots[1], (
        "the live checkout cannot enter the verifier input after the baseline"
    )


def test_check_scans_the_staged_tree_before_the_baseline(tmp_path: Path) -> None:
    """A forbidden construct stops before the verifier sees the staged tree."""
    source_root = tmp_path / "source"
    source_file = source_root / "proof" / "main.rs"
    source_file.parent.mkdir(parents=True)
    source_file.write_text(
        "fn body() {\n    assume(false);\n}\n", encoding="utf-8"
    )
    tree = catalogue.ProofTree(
        name="forbidden",
        entry=Path("proof/main.rs"),
        sources=(Path("proof"),),
    )
    control = catalogue.Control(
        tree=tree,
        kind="body",
        name="forbidden-control",
        path=Path("proof/main.rs"),
        anchor="assume(false);",
        replacement="assert(false);",
        expects=("assert(false);",),
        obligation="body",
    )

    def fail(*_arguments: object) -> subprocess.CompletedProcess[str]:
        """A forbidden construct must stop before the verifier runs."""
        message = "the verifier ran on a forbidden staged tree"
        raise AssertionError(message)

    with pytest.raises(runner.ForbiddenConstructError) as raised:
        runner.check(
            source_root,
            (tree,),
            (control,),
            tmp_path / "verus",
            tmp_path / "z3",
            runner=fail,
        )
    assert raised.value.findings == ("proof/main.rs:2: assume or admit",)


def test_check_creates_scratch_under_target(tmp_path: Path) -> None:
    """Disposable copies live under target/, not the ambient temp directory."""
    source_root = tmp_path / "source"
    source_file = source_root / "proof" / "main.rs"
    source_file.parent.mkdir(parents=True)
    source_file.write_text("fn body() {}\n", encoding="utf-8")
    tree = catalogue.ProofTree(
        name="located", entry=Path("proof/main.rs"), sources=(Path("proof"),)
    )
    control = catalogue.Control(
        tree=tree,
        kind="body",
        name="located-control",
        path=Path("proof/main.rs"),
        anchor="fn body() {}",
        replacement="fn body() {\n}",
        expects=("fn body() {",),
        obligation="body",
    )
    seen: list[Path] = []

    def fake_run(
        _verus: Path, _z3: Path, scratch: Path, _entry: Path
    ) -> subprocess.CompletedProcess[str]:
        """Record the staged root, verify the baseline and reject the control."""
        seen.append(scratch)
        if len(seen) == 1:
            return completed(0, "verification results:: 1 verified, 0 errors\n")
        return completed(
            1,
            "error: rejected fn body() {\n"
            "  --> proof/main.rs:1:1\n"
            "verification results:: 0 verified, 1 errors\n",
        )

    runner.check(
        source_root,
        (tree,),
        (control,),
        tmp_path / "verus",
        tmp_path / "z3",
        runner=fake_run,
    )
    assert len(seen) == 2, "the baseline and the control both run the verifier"
    assert seen[0] == seen[1], "the baseline and the control share one scratch tree"
    assert seen[0].parent == source_root / "target", (
        "the scratch tree is created directly under target/"
    )
    assert not seen[0].exists(), "the scratch tree is removed after the check"


def test_check_refuses_a_tree_with_no_controls(tmp_path: Path) -> None:
    """A verified proof with no negative evidence is a configuration fault."""
    tree = catalogue.ProofTree(
        name="bare",
        entry=catalogue.PROOF_DIR / "audit_settlement.rs",
        sources=(catalogue.PROOF_DIR, catalogue.SETTLEMENT_DIR),
    )

    def unreachable(*_arguments: object) -> subprocess.CompletedProcess[str]:
        """Fail the test if an uncontrollable tree reaches the verifier."""
        message = "a tree with no controls must not run the verifier"
        raise AssertionError(message)

    with pytest.raises(runner.ControlError, match="no controls"):
        runner.check(
            ROOT,
            (tree,),
            (),
            tmp_path / "verus",
            tmp_path / "z3",
            runner=unreachable,
        )


def test_every_tree_has_body_and_specification_controls() -> None:
    """Each proof is shown sensitive to both its code and its specification."""
    for tree in catalogue.TREES:
        kinds = {control.kind for control in catalogue.CONTROLS if control.tree == tree}
        assert kinds == {"body", "spec"}, (
            f"the {tree.name} proof must cover both kinds of defect"
        )


@pytest.mark.parametrize(
    ("tree", "module_dir", "spec_name"),
    [
        pytest.param(
            catalogue.ADMISSION,
            catalogue.KERNEL_DIR,
            "admission_spec.rs",
            id="admission",
        ),
        pytest.param(
            catalogue.SETTLEMENT,
            catalogue.SETTLEMENT_DIR,
            "audit_settlement_spec.rs",
            id="settlement",
        ),
        pytest.param(
            catalogue.CAPTURE,
            catalogue.CAPTURE_DIR,
            "boundary_capture_spec.rs",
            id="capture",
        ),
    ],
)
def test_stage_preserves_the_relative_paths(
    tmp_path: Path, tree: catalogue.ProofTree, module_dir: Path, spec_name: str
) -> None:
    """Each proof's relative includes resolve in the staged tree."""
    runner.stage(ROOT, tmp_path, tree)
    assert (tmp_path / tree.entry).is_file(), "the proof entry point is staged"
    assert (tmp_path / module_dir / "mod.rs").is_file(), "the module tree is staged"
    assert (tmp_path / catalogue.PROOF_DIR / spec_name).is_file(), (
        "the specification is staged"
    )


def test_verus_paths_reads_the_pin() -> None:
    """The default binary paths follow the pin file."""
    version = (ROOT / runner.VERSION_FILE).read_text(encoding="utf-8").strip()
    verus, z3 = runner.verus_paths(ROOT)
    assert verus == ROOT / ".verus" / version / "verus" / "verus", (
        "the Verus path follows the pin"
    )
    assert z3 == ROOT / ".verus" / "z3" / "z3", "the Z3 path is the install path"


def test_pinned_version_rejects_an_empty_pin(tmp_path: Path) -> None:
    """An empty pin cannot name a binary, so it fails closed."""
    pin = tmp_path / runner.VERSION_FILE
    pin.parent.mkdir(parents=True)
    pin.write_text("\n", encoding="utf-8")
    with pytest.raises(runner.ControlError, match="empty"):
        runner.pinned_version(tmp_path)


def test_main_reports_a_missing_verifier(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    """An absent Verus install is a setup error, not a control failure."""
    code = cli.main(["--root", str(ROOT), "--verus", str(tmp_path / "missing")])
    assert code == 2, "a missing verifier is a setup error"
    assert "make install-verus" in capsys.readouterr().err, (
        "the diagnostic names the install target"
    )
