"""Command-boundary tests for the Verus negative controls (EP-M4).

The unit tests call `check()` with an injected runner. These tests cross the
process boundary: they invoke the script the way `make verus-controls` does,
with a stand-in verifier that records how it was called and answers according to
the staged tree. No test runs the real Verus binary, and none establishes proof
evidence; the real proof and its controls are the `make verus` gate's business.

Covered at this boundary: successful orchestration, missing tools, a broken
baseline, a mutation the verifier accepts, and a rejection attributed to an
unrelated obligation. Each test asserts the exit status and the diagnostic; the
orchestration test also asserts the working directory, so the staged root, not
the source repository, is what the verifier edits.
"""

from __future__ import annotations

import hashlib
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

import check_verus_controls as cli
import verus_control_catalogue as catalogue
import verus_control_runner as runner
import verus_diagnostics as diagnostics_module
import pytest

ROOT = Path(cli.__file__).resolve().parents[1]
SCRIPT = Path(cli.__file__).resolve()

FAKE_VERUS = '''#!{python}
"""A stand-in for the pinned Verus binary, driven by the staged tree."""

import hashlib
import json
import os
import re
import sys
from pathlib import Path

here = Path(__file__).resolve().parent
manifest = json.loads((here / "controls.json").read_text(encoding="utf-8"))
mode = os.environ.get("FAKE_VERUS_MODE", "success")
where = os.environ.get("FAKE_VERUS_LOCATION", "declaration")
record = {{
    "argv": sys.argv[1:],
    "cwd": str(Path.cwd()),
    "z3": os.environ.get("VERUS_Z3_PATH"),
}}
with (here / "calls.log").open("a", encoding="utf-8") as log:
    log.write(json.dumps(record) + "\\n")

mutated = None
mutated_path = None
by_digest = {{control["digest"]: control for control in manifest["controls"]}}
for path in sorted(Path.cwd().rglob("*.rs")):
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    if digest in by_digest:
        mutated = by_digest[digest]["expects"]
        mutated_path = path
        break

DECLARATION = re.compile(
    r"^\\s*(?:pub(?:\\s*\\([^)]*\\))?\\s+)?(?:(?:proof|spec|open\\s+spec)\\s+)?fn\\s+(\\w+)"
)

def relative(candidate):
    """The candidate's path relative to the staged root, in posix form."""
    return candidate.relative_to(Path.cwd()).as_posix()

def located_block(obligation, kind=None):
    """Point at `obligation`: its declaration, ensures clause or body."""
    kind = kind or where
    for candidate in sorted(Path.cwd().rglob("*.rs")):
        lines = candidate.read_text(encoding="utf-8").splitlines()
        for number, line in enumerate(lines, 1):
            match = DECLARATION.match(line)
            if match and match.group(1) == obligation:
                if kind == "declaration":
                    return f"  --> {{relative(candidate)}}:{{number}}:1"
                if kind == "ensures":
                    for offset in range(number, min(len(lines), number + 80)):
                        if "ensures" in lines[offset]:
                            return (
                                f"  --> {{relative(candidate)}}:{{offset + 1}}:1"
                            )
                    raise SystemExit(f"no ensures clause for {{obligation}}")
                if kind == "body":
                    for offset in range(number, min(len(lines), number + 120)):
                        if lines[offset].strip() == "{{":
                            target = min(offset + 2, len(lines))
                            if target <= len(lines) and DECLARATION.match(
                                lines[target - 1]
                            ):
                                target = offset + 1
                            return f"  --> {{relative(candidate)}}:{{target}}:1"
                    raise SystemExit(f"no body for {{obligation}}")
                raise SystemExit(f"unknown location kind {{kind!r}}")
    return f"  --> {{relative(mutated_path)}}:1:1"

def neighbour_block(obligation):
    """Point at an interior line of another function in the obligation's file."""
    lines = mutated_path.read_text(encoding="utf-8").splitlines()
    current = None
    opening = None
    for number, line in enumerate(lines, 1):
        match = DECLARATION.match(line)
        if match and match.group(1) != obligation:
            current = match.group(1)
            opening = None
        elif current is not None and opening is None and line.strip().endswith("{{"):
            opening = number
        elif opening is not None and line.strip() == "}}":
            if number > opening + 1:
                chosen = opening + 1
                location = f"{{relative(mutated_path)}}:{{chosen}}:1"
                (here / "neighbour.json").write_text(
                    json.dumps(
                        {{
                            "location": location,
                            "function": current,
                            "line_is_declaration": bool(
                                DECLARATION.match(lines[chosen - 1])
                            ),
                        }}
                    ),
                    encoding="utf-8",
                )
                return f"  --> {{location}}"
            current = None
            opening = None
        elif DECLARATION.match(line):
            current = None
            opening = None
    return f"  --> {{relative(mutated_path)}}:1:1"

if mode == "baseline-failure":
    print("error: the baseline is broken")
    print("verification results:: 59 verified, 1 errors")
    sys.exit(1)
if mode == "always-accept":
    print("verification results:: 59 verified, 0 errors")
    sys.exit(0)
if mutated is not None and mode == "unrelated":
    print("error: an unrelated obligation failed")
    print("verification results:: 59 verified, 1 errors")
    sys.exit(1)
if mutated is not None and mode == "scattered":
    control = by_digest[hashlib.sha256(mutated_path.read_bytes()).hexdigest()]
    for expected in mutated:
        print(f"error: {{expected}}")
        print(located_block(control["obligation"]))
    print("verification results:: 58 verified, 1 errors")
    sys.exit(1)
if mutated is not None and mode == "neighbour":
    control = by_digest[hashlib.sha256(mutated_path.read_bytes()).hexdigest()]
    print("error: rejected in a neighbouring function: " + " ".join(mutated))
    print(neighbour_block(control["obligation"]))
    print("verification results:: 58 verified, 1 errors")
    sys.exit(1)
if mutated is not None:
    control = by_digest[hashlib.sha256(mutated_path.read_bytes()).hexdigest()]
    print("error: rejected at the control's obligation: " + " ".join(mutated))
    print(located_block(control["obligation"]))
    print("verification results:: 58 verified, 1 errors")
    sys.exit(1)
print("verification results:: 59 verified, 0 errors")
sys.exit(0)
'''


@pytest.fixture
def fake_tools(tmp_path: Path) -> Path:
    """Write the stand-in verifier and the scenario manifest beside it."""
    bin_dir = tmp_path / "bin"
    bin_dir.mkdir()
    verus = bin_dir / "verus"
    verus.write_text(FAKE_VERUS.format(python=sys.executable), encoding="utf-8")
    verus.chmod(0o755)
    manifest = {
        "controls": [
            {
                "name": control.name,
                "digest": hashlib.sha256(
                    runner.apply_control(ROOT, control).encode("utf-8")
                ).hexdigest(),
                "expects": list(control.expects),
                "obligation": control.obligation,
            }
            for control in catalogue.CONTROLS
        ]
    }
    (bin_dir / "controls.json").write_text(json.dumps(manifest), encoding="utf-8")
    return bin_dir


def z3_binary(fake_tools: Path) -> Path:
    """A file that satisfies the script's `is_file` check for Z3."""
    z3 = fake_tools / "z3"
    z3.write_text("", encoding="utf-8")
    return z3


def run_controls(
    *arguments: str | Path,
    mode: str = "success",
    location: str = "declaration",
) -> subprocess.CompletedProcess[str]:
    """Run the controls script as the Makefile's recipe would."""
    environment = dict(os.environ)
    environment["FAKE_VERUS_MODE"] = mode
    environment["FAKE_VERUS_LOCATION"] = location
    return subprocess.run(
        [sys.executable, str(SCRIPT), *(str(argument) for argument in arguments)],
        capture_output=True,
        text=True,
        timeout=120,
        check=False,
        env=environment,
    )


def calls(fake_tools: Path) -> list[dict[str, object]]:
    """The verifier invocations recorded by the stand-in."""
    log = fake_tools / "calls.log"
    if not log.is_file():
        return []
    return [
        json.loads(line)
        for line in log.read_text(encoding="utf-8").splitlines()
        if line.strip()
    ]


def emitted_location(line: str) -> tuple[str, int]:
    """The source path and line named by one evidence line."""
    location = line.rsplit(" at ", 1)[1].split(" in ", 1)[0]
    path, line_number, _column = location.rsplit(":", 2)
    return path, int(line_number)


def declaration_line(lines: list[str], obligation: str, path: str) -> int:
    """The line of `obligation`'s declaration in the staged source lines."""
    text = "\n".join(lines)
    for match in diagnostics_module.TOKEN.finditer(text):
        if match.group("name") == obligation:
            return text.count("\n", 0, match.start()) + 1
    message = f"{obligation} is not declared in {path}"
    raise AssertionError(message)


def test_runs_the_baseline_and_every_control(fake_tools: Path) -> None:
    """A clean orchestration runs each control once after a clean baseline."""
    verus = fake_tools / "verus"
    z3 = z3_binary(fake_tools)

    result = run_controls("--root", ROOT, "--verus", verus, "--z3", z3)

    assert result.returncode == 0, result.stderr
    lines = result.stdout.splitlines()
    assert len(lines) == len(catalogue.CONTROLS), "one evidence line per control"
    for control, line in zip(catalogue.CONTROLS, lines, strict=True):
        assert line.startswith(
            f"{control.kind}:{control.name}: rejected; output contained"
        ), line
    recorded = calls(fake_tools)
    assert len(recorded) == len(catalogue.CONTROLS) + len(catalogue.TREES), (
        "each tree's baseline runs once before its controls"
    )
    assert all(call["z3"] == str(z3) for call in recorded), (
        "the runner forwards the pinned Z3 path"
    )
    assert all(
        call["argv"][:2] == ["--multiple-errors", str(runner.MULTIPLE_ERRORS)]
        for call in recorded
    ), "every run reports every failing obligation, not only the first"
    entries = {call["argv"][-1] for call in recorded}
    assert entries == {tree.entry.as_posix() for tree in catalogue.TREES}, (
        "the runner names each staged proof entry point"
    )
    for tree in catalogue.TREES:
        staged = {
            Path(call["cwd"])
            for call in recorded
            if call["argv"][-1] == tree.entry.as_posix()
        }
        assert len(staged) == 1, (
            "every run of one tree uses the same staged root, so each control "
            "edits one tree"
        )
        (directory,) = staged
        assert directory.name.startswith(f"polean-verus-controls-{tree.name}-"), (
            "the working directory is the script's own scratch tree"
        )
        assert directory.parent == ROOT / "target", (
            "controls run only in disposable copies under target/"
        )
        assert not directory.is_relative_to(ROOT / "verus"), (
            "the verifier runs on the staged copy, leaving the source unchanged"
        )
        assert not directory.exists(), "the scratch tree is removed after the run"


@pytest.mark.parametrize("missing", ["verus", "z3"])
def test_reports_missing_tools(fake_tools: Path, missing: str) -> None:
    """An absent tool is a setup error, reported before any control runs."""
    verus = fake_tools / "verus"
    z3 = z3_binary(fake_tools)
    absent = fake_tools / f"absent-{missing}"

    result = run_controls(
        "--root",
        ROOT,
        "--verus",
        absent if missing == "verus" else verus,
        "--z3",
        absent if missing == "z3" else z3,
    )

    assert result.returncode == 2, "a missing tool is a setup error"
    assert "make install-verus" in result.stderr, (
        "the diagnostic names the install target"
    )
    assert calls(fake_tools) == [], "no control ran"


def test_reports_a_baseline_failure(fake_tools: Path) -> None:
    """A baseline that does not verify stops before any control is attributed."""
    result = run_controls(
        "--root",
        ROOT,
        "--verus",
        fake_tools / "verus",
        "--z3",
        z3_binary(fake_tools),
        mode="baseline-failure",
    )

    assert result.returncode == 1, "a broken baseline is a failure"
    assert "unmodified staged proof did not verify" in result.stderr, (
        "the diagnostic names the broken baseline"
    )
    assert len(calls(fake_tools)) == 1, "only the baseline ran"


def test_reports_an_accepted_mutation(fake_tools: Path) -> None:
    """A verifier that accepts a mutated kernel is reported as a failure."""
    result = run_controls(
        "--root",
        ROOT,
        "--verus",
        fake_tools / "verus",
        "--z3",
        z3_binary(fake_tools),
        mode="always-accept",
    )

    assert result.returncode == 1, "an accepted defect is a failure"
    assert "Verus accepted the defect" in result.stderr, (
        "the diagnostic names the accepted defect"
    )


def test_reports_an_unrelated_rejection(fake_tools: Path) -> None:
    """A rejection elsewhere is not credited to the control's obligation."""
    result = run_controls(
        "--root",
        ROOT,
        "--verus",
        fake_tools / "verus",
        "--z3",
        z3_binary(fake_tools),
        mode="unrelated",
    )

    assert result.returncode == 1, "an unrelated failure cannot pass a control"
    assert "the output lacks" in result.stderr, (
        "the diagnostic names the missing obligation"
    )


def test_reports_expectations_split_across_diagnostics(fake_tools: Path) -> None:
    """Expectations that appear only in separate diagnostics are not attributed."""
    result = run_controls(
        "--root",
        ROOT,
        "--verus",
        fake_tools / "verus",
        "--z3",
        z3_binary(fake_tools),
        mode="scattered",
    )

    assert result.returncode == 1, "a scattered match cannot pass a control"
    assert "no located diagnostic at" in result.stderr, (
        "the diagnostic explains that no one located obligation held every expectation"
    )


@pytest.mark.parametrize("location", ["declaration", "ensures", "body"])
def test_attributes_locations_inside_the_obligation(
    fake_tools: Path, location: str
) -> None:
    """A diagnostic anywhere in the obligation resolves to its function."""
    result = run_controls(
        "--root",
        ROOT,
        "--verus",
        fake_tools / "verus",
        "--z3",
        z3_binary(fake_tools),
        location=location,
    )

    assert result.returncode == 0, result.stderr
    lines = result.stdout.splitlines()
    assert len(lines) == len(catalogue.CONTROLS), "one evidence line per control"
    for control, line in zip(catalogue.CONTROLS, lines, strict=True):
        assert line.endswith(f" in {control.obligation}"), (
            f"the {location} location resolved to the control's obligation: {line}"
        )
        path, line_number = emitted_location(line)
        source_path = ROOT / path
        staged_text = (
            runner.apply_control(ROOT, control)
            if control.path.as_posix() == path
            else source_path.read_text(encoding="utf-8")
        )
        source_lines = staged_text.splitlines()
        declared = declaration_line(source_lines, control.obligation, path)
        assert 1 <= line_number <= len(source_lines), line
        if location == "declaration":
            assert line_number == declared, (
                f"the declaration case points at {control.obligation}'s "
                f"declaration: {line}"
            )
        else:
            assert line_number > declared, (
                f"the {location} case points inside {control.obligation}: {line}"
            )
            if location == "ensures":
                assert "ensures" in source_lines[line_number - 1], (
                    f"the ensures case points at an ensures clause: {line}"
                )
            else:
                assert not diagnostics_module.TOKEN.match(
                    source_lines[line_number - 1]
                ), f"the body case points inside a body, not a declaration: {line}"


def test_rejects_a_location_inside_a_neighbouring_function(
    fake_tools: Path,
) -> None:
    """A rejection located in another function is not credited to the obligation."""
    result = run_controls(
        "--root",
        ROOT,
        "--verus",
        fake_tools / "verus",
        "--z3",
        z3_binary(fake_tools),
        mode="neighbour",
    )

    assert result.returncode == 1, "a neighbouring rejection cannot pass a control"
    assert "no located diagnostic at" in result.stderr, (
        "the diagnostic explains that the matching record named another function"
    )
    chosen = json.loads((fake_tools / "neighbour.json").read_text(encoding="utf-8"))
    assert not chosen["line_is_declaration"], (
        "the neighbouring location is an interior line, not a declaration"
    )
    assert chosen["function"] in result.stderr, (
        "the diagnostic names the function whose interior rejected the edit"
    )


def test_refuses_a_staged_forbidden_construct(
    fake_tools: Path, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    """A forbidden construct in a staged tree exits 1 and names the finding."""
    root = tmp_path / "root"
    shutil.copytree(ROOT / "verus", root / "verus")
    kernel = Path("tests/admission/recognizer/kernel")
    shutil.copytree(ROOT / kernel, root / kernel)
    (root / "tools" / "verus").mkdir(parents=True)
    shutil.copy2(
        ROOT / "tools" / "verus" / "VERSION", root / "tools" / "verus" / "VERSION"
    )
    entry = root / "verus" / "admission_recognizer.rs"
    entry.write_text(
        entry.read_text(encoding="utf-8") + "\nfn leak() { assume(false); }\n",
        encoding="utf-8",
    )
    status = cli.main(
        [
            "--root",
            str(root),
            "--verus",
            str(fake_tools / "verus"),
            "--z3",
            str(z3_binary(fake_tools)),
        ]
    )
    captured = capsys.readouterr()
    assert status == 1, "the command must refuse a forbidden construct"
    assert "forbidden construct: verus/admission_recognizer.rs:" in captured.err
    assert "assume or admit" in captured.err
