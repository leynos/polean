"""Fresh domain, rules, source and tools fixtures for the opt-in controls."""

from __future__ import annotations

import json
import os
from pathlib import Path
from typing import TYPE_CHECKING

import pytest

if TYPE_CHECKING:
    from jsonschema.protocols import Validator

    from .model import Rules
    from .replay import Tools


@pytest.fixture
def domain() -> Validator:
    """Load the reviewed request domain for one test.

    Returns
    -------
    Validator
        Validator for the pinned concrete request schema.
    """
    from jsonschema import Draft202012Validator

    return Draft202012Validator(
        json.loads(Path("contracts/request.schema.json").read_text())
    )


@pytest.fixture
def rules() -> Rules:
    """Load the reviewed reference policy for one test.

    Returns
    -------
    Rules
        A fresh list of rule bodies from the reference IR.
    """
    return json.loads(Path("examples/tenant-write/policy.json").read_text())["rules"]


@pytest.fixture
def source() -> str:
    """Read the repository-owned template independently for each test.

    Returns
    -------
    str
        The trusted Lean source, including all proof blocks.
    """
    return Path(__file__).with_name("Spike.lean").read_text()


@pytest.fixture
def tools() -> Tools:
    """Bind the provisioned Lean and audit tools to the local job directory.

    Returns
    -------
    Tools
        Process settings with a private copy of the environment.
    """
    from .replay import Tools

    return Tools(
        "lean",
        Path("lean/.lake/build/bin/polean-audit").resolve(),
        Path(".polean"),
        os.environ.copy(),
    )
