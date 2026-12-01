"""Contract tests for the nextest timeout profiles.

`make test` runs the admission compile-fail guard twice: once through
`test-warmup` under the `warmup` profile, which pays a cold nested build, and
once inside the timed suite under `default`. Both passes select the same test
by name through their own profile override, because a profile's overrides are
its own and nextest has no filterset predicate for a test group.

Nothing else keeps those two spellings, the selected profile, and the nesting
of the bounds in step. A rename of the test would leave both overrides matching
nothing, and the guard would silently lose its serial group and its allowance;
`make test-warmup` naming the wrong profile would put the cold build back
inside the 30-minute bound it exists to escape. Each property is held here.
"""

from __future__ import annotations

import re
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
GUARD = (
    "test(=compile_fail::tests::"
    "the_protected_matches_stop_the_build_when_a_variant_is_unhandled)"
)


def _profiles() -> dict:
    """Parse the repository's nextest configuration."""
    return tomllib.loads((ROOT / ".config" / "nextest.toml").read_text("utf-8"))


def _recipe(target: str) -> str:
    """Return the text of one Makefile target's recipe."""
    makefile = (ROOT / "Makefile").read_text("utf-8")
    pattern = rf"^{re.escape(target)}:[^\n]*\n((?:\t[^\n]*\n)*)"
    match = re.search(pattern, makefile, re.MULTILINE)
    assert match, f"the Makefile must define {target}"
    return match.group(1)


def _guard_override(profile: dict) -> dict:
    """Return the override that selects the admission guard."""
    overrides = profile["overrides"]
    selected = [entry for entry in overrides if entry["filter"] == GUARD]
    assert len(selected) == 1, (
        f"exactly one override must select the admission guard, found {len(selected)}"
    )
    return selected[0]


def _terminate_after(override: dict) -> int:
    """Return the override's `terminate-after`, in warning periods."""
    return override["slow-timeout"]["terminate-after"]


def _period_seconds(override: dict) -> int:
    """Return the override's warning period, in seconds."""
    period = override["slow-timeout"]["period"]
    match = re.fullmatch(r"(\d+)s", period)
    assert match, f"the warning period must be whole seconds, found {period!r}"
    return int(match.group(1))


def _allowance_seconds(override: dict) -> int:
    """Return the override's whole per-test allowance, in seconds.

    The allowance is the warning period times the number of periods before
    termination, not the period count alone. Two profiles can share a count and
    still differ in duration if their periods differ, so the comparison below
    must be over seconds.
    """
    return _period_seconds(override) * _terminate_after(override)


def test_both_profiles_bound_the_same_guard() -> None:
    """The timed pass and the warm-up select the guard by the identical filter."""
    profiles = _profiles()
    default = _guard_override(profiles["profile"]["default"])
    warmup = _guard_override(profiles["profile"]["warmup"])
    assert default["filter"] == warmup["filter"] == GUARD, (
        "the two profiles must select the same test, and it must still be the "
        "guard's name; a rename breaks both overrides at once"
    )


def test_both_profiles_serialise_the_guard() -> None:
    """The guard runs alone in both passes, because both start a child cargo."""
    profiles = _profiles()
    for name in ("default", "warmup"):
        override = _guard_override(profiles["profile"][name])
        assert override["test-group"] == "nested-cargo-builds", (
            f"the {name} profile must put the guard in the serial group"
        )


def test_the_warmup_allowance_exceeds_the_timed_one() -> None:
    """The warm-up pays the cold build, so it is allowed longer than the timed pass."""
    profiles = _profiles()
    default = _guard_override(profiles["profile"]["default"])
    warmup = _guard_override(profiles["profile"]["warmup"])
    assert _allowance_seconds(warmup) > _allowance_seconds(default), (
        "the warm-up must outlast the timed pass, or a cold build is killed "
        "during the pass meant to absorb it; compare seconds, not period "
        "counts, since the periods may differ"
    )


def test_every_global_bound_exceeds_every_per_test_bound() -> None:
    """Each profile's whole-run bound stays above its own longest test bound."""
    profiles = _profiles()
    for name, profile in profiles["profile"].items():
        global_timeout = profile["global-timeout"]
        match = re.fullmatch(r"(\d+)m", global_timeout)
        assert match, f"{name}'s global-timeout must be whole minutes"
        global_seconds = int(match.group(1)) * 60
        for override in profile.get("overrides", []):
            allowance = _allowance_seconds(override)
            assert global_seconds > allowance, (
                f"{name}'s global-timeout of {global_timeout} must exceed the "
                f"{allowance}s per-test allowance of {override['filter']}"
            )


def test_the_warmup_recipe_selects_the_warmup_profile() -> None:
    """`make test-warmup` must run the profile that grants the longer allowance."""
    recipe = _recipe("test-warmup")
    assert "--profile warmup" in recipe, (
        "test-warmup must select the warmup profile; the default profile's "
        "bound would cap the cold build it exists to absorb"
    )


def test_the_timed_suite_warm_up_precedes_it() -> None:
    """`make test` depends on the warm-up, and runs the default profile."""
    makefile = (ROOT / "Makefile").read_text("utf-8")
    header = re.search(r"^test:([^\n]*)\n", makefile, re.MULTILINE)
    assert header, "the Makefile must define a test target"
    assert "test-warmup" in header.group(1), (
        "make test must warm the nested build before its timed pass"
    )
    recipe = _recipe("test")
    assert "--profile warmup" not in recipe, (
        "the timed pass itself must use the default profile, whose shorter "
        "bound is the hang detector for the suite"
    )
