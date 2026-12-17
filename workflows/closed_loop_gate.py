"""Closed-loop multi-agent workflow for Antigravity CLI (`agy`) `run_workflow`.

Orchestrates:
1. Architect planning & disjoint file ownership per Gate (.openkb/SHARED/poc-evaluation-gates.md)
2. Parallel implementation workers in isolated `branch` workspaces returning git patches
3. Serialized patch application + PAL boundary audit + single-queue build/verify runner
4. Iterative repair loop until all Gate checks pass or `max_iterations` is reached.
"""

import json
import shlex
import subprocess
from pathlib import Path

ROOT = Path(WORKSPACES[0]) if WORKSPACES else Path.cwd()

GATE = int(args.get("gate", 0))
GOAL = str(args.get("goal", f"Implement and verify Gate {GATE} deliverables"))
MAX_ITERATIONS = int(args.get("max_iterations", 3))
VERIFY_CMD = str(args.get("verify_cmd", "cargo check --workspace && cargo test --workspace"))
DISTROBOX_NAME = str(args.get("distrobox_name", "")).strip()
WORKER_MODEL = str(args.get("worker_model", "inherit"))

PLAN_SCHEMA = {
    "type": "object",
    "properties": {
        "tasks": {
            "type": "array",
            "items": {
                "type": "object",
                "properties": {
                    "id": {"type": "string"},
                    "role": {"type": "string"},
                    "owned_paths": {"type": "array", "items": {"type": "string"}},
                    "instructions": {"type": "string"},
                },
                "required": ["id", "role", "owned_paths", "instructions"],
            },
        }
    },
    "required": ["tasks"],
}

WORKER_SCHEMA = {
    "type": "object",
    "properties": {
        "task_id": {"type": "string"},
        "summary": {"type": "string"},
        "files_changed": {"type": "array", "items": {"type": "string"}},
        "patch": {"type": "string"},
    },
    "required": ["task_id", "summary", "files_changed", "patch"],
}

AUDIT_SCHEMA = {
    "type": "object",
    "properties": {
        "passed": {"type": "boolean"},
        "findings": {"type": "array", "items": {"type": "string"}},
    },
    "required": ["passed", "findings"],
}


def run_serialized_verify(cmd: str) -> tuple[int, str]:
    """Run build/test verification serially to protect 2-core edge hosts."""
    if DISTROBOX_NAME:
        full_cmd = ["distrobox", "enter", DISTROBOX_NAME, "--", "bash", "-lc", cmd]
    else:
        full_cmd = ["bash", "-lc", cmd]

    proc = subprocess.run(
        full_cmd,
        cwd=str(ROOT),
        capture_output=True,
        text=True,
        timeout=600,
    )
    combined = (proc.stdout or "") + ("\n" + proc.stderr if proc.stderr else "")
    return proc.returncode, combined[-12000:]


def apply_patch(task_id: str, patch_text: str) -> tuple[bool, str]:
    """Validate and apply a unified git diff patch onto the main workspace."""
    if not patch_text.strip():
        return True, f"[{task_id}] empty patch (no-op)"

    check = subprocess.run(
        ["git", "apply", "--check", "-"],
        input=patch_text,
        cwd=str(ROOT),
        capture_output=True,
        text=True,
    )
    if check.returncode != 0:
        return False, f"[{task_id}] git apply --check failed:\n{check.stderr}"

    apply_res = subprocess.run(
        ["git", "apply", "-"],
        input=patch_text,
        cwd=str(ROOT),
        capture_output=True,
        text=True,
    )
    if apply_res.returncode != 0:
        return False, f"[{task_id}] git apply failed:\n{apply_res.stderr}"
    return True, f"[{task_id}] applied patch cleanly"


phase(f"Gate {GATE} — Plan")
plan = await agent(
    prompt=f"""You are `architect-coordinator` for `subpixel-mcp` at `{ROOT}`.
Read `.openkb/SHARED/poc-evaluation-gates.md` (specifically Gate {GATE}), `.openkb/SHARED/decision-log.md`, and inspect the existing repo files (`Cargo.toml`, `crates/` if present).

Goal for this run: {GOAL}
Verification command that will run after edits: `{VERIFY_CMD}`

Decompose the work into 1 to 6 disjoint implementation tasks with non-overlapping `owned_paths` so parallel workers never conflict.
Keep `subpixel-core` 100% pure Rust with zero OS/C-FFI/MCP coupling.
Return the task list via `finish`.""",
    schema=PLAN_SCHEMA,
    role=f"Architect Gate {GATE}",
    workspace="inherit",
)

tasks = plan.get("tasks", [])
log(f"Planned {len(tasks)} parallel task(s) for Gate {GATE}")

last_feedback = ""
passed = False

for iteration in range(1, MAX_ITERATIONS + 1):
    phase(f"Gate {GATE} — Iteration {iteration}/{MAX_ITERATIONS}: Implement")

    async def run_worker(t):
        owned = ", ".join(t["owned_paths"])
        feedback_block = f"\n\nPrevious iteration feedback to fix:\n{last_feedback}\n" if last_feedback else ""
        return await agent(
            prompt=f"""You are worker `{t['id']}` ({t['role']}) in an isolated `branch` workspace.
Strictly edit ONLY your owned paths: {owned}.
Do not run heavy global workspace builds if unnecessary; focus on accurate implementation and local checks if tiny.

Task instructions:
{t['instructions']}
{feedback_block}
Before calling `finish`:
1. Run `git status -s` and `git add -N` on any new files inside your owned paths.
2. Run `git diff -- { ' '.join(shlex.quote(p) for p in t['owned_paths']) }` to capture the exact unified patch.
3. Return `task_id`, `summary`, `files_changed`, and the exact `patch` string in `finish`.""",
            schema=WORKER_SCHEMA,
            role=f"{t['id']} ({t['role']})",
            workspace="branch",
            model=WORKER_MODEL,
        )

    worker_results = await parallel(tasks, run_worker)

    phase(f"Gate {GATE} — Iteration {iteration}: Apply & Serial Verify")
    patch_errors = []
    for res in worker_results:
        ok, msg = apply_patch(res["task_id"], res["patch"])
        log(msg)
        if not ok:
            patch_errors.append(msg)

    if patch_errors:
        last_feedback = "Patch application conflicts/errors:\n" + "\n".join(patch_errors)
        log("Patch apply failed; looping for repair.")
        continue

    audit = await agent(
        prompt=f"""You are `pal-boundary-auditor`. Inspect `crates/subpixel-core` (if it exists) and recent workspace changes (`git diff --stat`).
Verify there are NO Linux/Wayland/Windows/macOS/C-FFI/MCP transport dependencies or leaky types inside `subpixel-core`.
Return `passed` and concise `findings`.""",
        schema=AUDIT_SCHEMA,
        role="PAL Boundary Auditor",
        workspace="inherit",
        model="flash",
    )
    log(f"PAL audit passed={audit['passed']} findings={audit['findings']}")

    rc, verify_output = run_serialized_verify(VERIFY_CMD)
    log(f"Verify command exited with code {rc}")
    print(verify_output)

    if rc == 0 and audit["passed"]:
        passed = True
        log(f"Gate {GATE} PASSED on iteration {iteration}!")
        break

    last_feedback = (
        f"PAL audit passed={audit['passed']}, findings={json.dumps(audit['findings'])}\n"
        f"Verify command `{VERIFY_CMD}` exited {rc}:\n{verify_output}"
    )

    if iteration < MAX_ITERATIONS:
        phase(f"Gate {GATE} — Iteration {iteration}: Replan Fixes")
        replan = await agent(
            prompt=f"""You are `architect-coordinator`. The previous iteration failed verification:
{last_feedback}

Produce a focused list of disjoint fix tasks (`owned_paths` non-overlapping) to resolve every error cleanly.""",
            schema=PLAN_SCHEMA,
            role=f"Architect Replan {iteration}",
            workspace="inherit",
        )
        tasks = replan.get("tasks", tasks)

result_summary = {
    "gate": GATE,
    "passed": passed,
    "iterations_used": iteration if tasks else 0,
    "verify_cmd": VERIFY_CMD,
    "last_feedback": "" if passed else last_feedback[-2000:],
}
print(json.dumps(result_summary, indent=2))
result_summary
