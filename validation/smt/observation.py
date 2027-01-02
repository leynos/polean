"""Observe an external runtime without modifying the search diagnostics.

The timing harness invokes this adapter only after search has finished.
"""

import json
import subprocess
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path

from jsonschema.protocols import Validator

from .adapter import Batch, Row, boolean_model
from .model import Policies, Request, replay


@dataclass(frozen=True)
class Opa:
    """External runtime configuration.

    Attributes
    ----------
    executable : str
        Path or command name for the pinned OPA.
    runner : Callable
        Process launcher accepting subprocess.run options.
    """

    executable: str
    runner: Callable[..., subprocess.CompletedProcess[str]] = subprocess.run


def observe_opa(
    folder: Path,
    request: Request,
    decision: bool,
    opa: Opa,
) -> bool:
    """Record runtime correspondence separately from the model result.

    Parameters
    ----------
    opa : Opa
        Executable and process launcher.
    folder : Path
        Fixture directory containing policy.rego.
    request : Request
        Schema-checked concrete input.
    decision : bool
        Original model decision.

    Returns
    -------
    bool
        Whether OPA agrees with the original model.

    Raises
    ------
    subprocess.CalledProcessError
        OPA exited unsuccessfully.
    subprocess.TimeoutExpired
        OPA exceeded ten seconds.
    OSError
        The executable could not be started.
    """
    result = opa.runner(
        [
            opa.executable,
            "eval",
            "-f",
            "raw",
            "-d",
            str(folder / "policy.rego"),
            "--stdin-input",
            "data.authz.allow",
        ],
        input=json.dumps(request),
        capture_output=True,
        text=True,
        timeout=10,
        check=True,
    )
    return result.stdout.strip() == json.dumps(decision)


def observe_batch(
    policies: Policies,
    rows: Batch,
    domain: Validator,
    observe: Callable[[str, Request, bool], bool],
) -> Batch:
    """Return enriched diagnostics without writing to solver results.

    Rows retain only projections and can come from independent callers.
    Revalidate each projection here before sending a request to OPA. The
    earlier timed comparison must also work without any runtime observer.

    Parameters
    ----------
    policies : Policies
        Rule lists for the observed fixtures.
    rows : Batch
        Original diagnostics, treated as read-only.
    domain : Validator
        Schema for concrete replay.
    observe : Callable
        Runtime observer bound to its executable and fixture folders.

    Returns
    -------
    Batch
        Fresh diagnostic mappings with OPA agreement for satisfying models.

    Raises
    ------
    RuntimeError
        An OPA invocation failed or timed out. No partial batch is returned.
    """

    def observed(key: str, task: str, row: Row) -> Row:
        """Attach a comparison only when there is a concrete witness."""
        outcome = row.copy()
        if "model" not in row:
            return outcome
        request, decision = replay(boolean_model(row), policies[key], task, domain)
        try:
            outcome["opa_agrees"] = observe(key, request, decision)
        except (OSError, subprocess.SubprocessError) as error:
            raise RuntimeError(f"OPA failed for {key}/{task}") from error
        return outcome

    return {
        key: {task: observed(key, task, row) for task, row in tasks.items()}
        for key, tasks in rows.items()
    }
