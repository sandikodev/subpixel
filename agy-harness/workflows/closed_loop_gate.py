"""Closed-loop multi-agent workflow for Antigravity CLI (`agy`) `run_workflow`.

Orchestrates:
1. Architect planning & disjoint file ownership per Gate (.openkb/SHARED/poc-evaluation-gates.md)
2. Parallel implementation workers in isolated `git worktree`s (under .openkb/PERSONAL/worktrees/)
3. Deterministic Python-side diff extraction + ownership check + serialized patch apply onto repo root
4. PAL boundary audit + single-queue build/verify runner
5. Iterative auto-repair loop until all Gate checks pass or `max_iterations` is reached.
"""

import json
import shlex
import shutil
import subprocess
from pathlib import Path


def resolve_repo_root() -> Path:
    if "repo_root" in args and args["repo_root"]:
        return Path(str(args["repo_root"])).resolve()
    cwd = Path.cwd()
    if (cwd / ".openkb/SHARED/poc-evaluation-gates.md").exists():
        return cwd
    for ws in WORKSPACES:
        p = Path(ws)
        if (p / ".openkb/SHARED/poc-evaluation-gates.md").exists():
            return p
    return cwd


ROOT = resolve_repo_root()
WORKTREE_BASE = ROOT / ".openkb/PERSONAL/worktrees"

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
    },
    "required": ["task_id", "summary", "files_changed"],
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


def create_worker_worktree(task_id: str) -> Path:
    """Create a detached git worktree seeded with current ROOT tracked/untracked state."""
    WORKTREE_BASE.mkdir(parents=True, exist_ok=True)
    wt_dir = WORKTREE_BASE / task_id
    if wt_dir.exists():
        subprocess.run(["git", "worktree", "remove", "--force", str(wt_dir)], cwd=str(ROOT), capture_output=True)
        shutil.rmtree(wt_dir, ignore_errors=True)

    subprocess.run(
        ["git", "worktree", "add", "--detach", str(wt_dir), "HEAD"],
        cwd=str(ROOT),
        check=True,
        capture_output=True,
        text=True,
    )

    # Sync any uncommitted workspace changes from ROOT into the worker worktree
    diff_proc = subprocess.run(["git", "diff", "HEAD"], cwd=str(ROOT), capture_output=True, text=True)
    if diff_proc.stdout.strip():
        subprocess.run(["git", "apply", "-"], input=diff_proc.stdout, cwd=str(wt_dir), check=True, text=True)

    untracked = subprocess.run(
        ["git", "ls-files", "--others", "--exclude-standard"],
        cwd=str(ROOT),
        capture_output=True,
        text=True,
    )
    for rel in untracked.stdout.splitlines():
        rel = rel.strip()
        if not rel or rel.startswith(".openkb/PERSONAL"):
            continue
        src = ROOT / rel
        dst = wt_dir / rel
        if src.is_file():
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(src, dst)

    return wt_dir


def extract_worktree_patch(wt_dir: Path, owned_paths: list[str]) -> str:
    """Deterministically stage new files inside owned_paths and extract git diff."""
    existing_owned = [p for p in owned_paths if (wt_dir / p).exists()]
    if not existing_owned:
        return ""

    subprocess.run(["git", "add", "-N", "--", *existing_owned], cwd=str(wt_dir), check=True, capture_output=True)
    diff = subprocess.run(
        ["git", "diff", "HEAD", "--", *existing_owned],
        cwd=str(wt_dir),
        check=True,
        capture_output=True,
        text=True,
    )
    return diff.stdout


def cleanup_worker_worktree(wt_dir: Path) -> None:
    subprocess.run(["git", "worktree", "remove", "--force", str(wt_dir)], cwd=str(ROOT), capture_output=True)
    shutil.rmtree(wt_dir, ignore_errors=True)


def apply_patch(task_id: str, patch_text: str) -> tuple[bool, str]:
    """Validate and apply a unified git diff patch onto ROOT."""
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
log(f"Repo root resolved to: {ROOT}")
plan = await agent(
    prompt=f"""You are `architect-coordinator` for `subpixel` at `{ROOT}`.
Read `{ROOT}/.openkb/SHARED/poc-evaluation-gates.md` (specifically Gate {GATE}), `{ROOT}/.openkb/SHARED/decision-log.md`, and inspect `{ROOT}` (`Cargo.toml`, `crates/` if present).

Goal for this run: {GOAL}
Verification command that will run after edits: `{VERIFY_CMD}`

Decompose the work into 1 to 6 disjoint implementation tasks with non-overlapping `owned_paths` (relative to `{ROOT}`) so parallel workers never conflict.
Keep `crates/subpixel-core` 100% pure Rust with zero OS/C-FFI/MCP coupling.
If `Cargo.toml` does not exist yet, assign `Cargo.toml` to a dedicated scaffold task or include it cleanly without overlapping another worker's `owned_paths`.
Return the task list via `finish`.""",
    schema=PLAN_SCHEMA,
    role=f"Architect Gate {GATE}",
    workspace="inherit",
)

tasks = plan.get("tasks", [])
log(f"Planned {len(tasks)} parallel task(s) for Gate {GATE}")

last_feedback = ""
passed = False
iterations_used = 0

for iteration in range(1, MAX_ITERATIONS + 1):
    iterations_used = iteration
    phase(f"Gate {GATE} — Iteration {iteration}/{MAX_ITERATIONS}: Implement")

    async def run_worker(t):
        wt_dir = create_worker_worktree(f"iter{iteration}_{t['id']}")
        owned = ", ".join(t["owned_paths"])
        feedback_block = f"\n\nPrevious iteration feedback to fix:\n{last_feedback}\n" if last_feedback else ""
        try:
            res = await agent(
                prompt=f"""You are worker `{t['id']}` ({t['role']}).
Work ONLY inside your isolated git worktree directory: `{wt_dir}`
Strictly create/edit ONLY your owned paths (relative to `{wt_dir}`): {owned}.
Do NOT edit files outside `{wt_dir}` and do NOT run heavy global `cargo build` across the whole workspace unless validating a single small crate if needed.

Task instructions:
{t['instructions']}
{feedback_block}
When finished, verify your edited files exist under `{wt_dir}` and return `task_id`, `summary`, and `files_changed` via `finish`.""",
                schema=WORKER_SCHEMA,
                role=f"{t['id']} ({t['role']})",
                workspace="inherit",
                model=WORKER_MODEL,
            )
            patch = extract_worktree_patch(wt_dir, t["owned_paths"])
            res["patch"] = patch
            return res
        finally:
            cleanup_worker_worktree(wt_dir)

    worker_results = await parallel(tasks, run_worker)

    phase(f"Gate {GATE} — Iteration {iteration}: Apply & Serial Verify")
    patch_errors = []
    for res in worker_results:
        ok, msg = apply_patch(res["task_id"], res.get("patch", ""))
        log(msg)
        if not ok:
            patch_errors.append(msg)

    if patch_errors:
        last_feedback = "Patch application conflicts/errors:\n" + "\n".join(patch_errors)
        log("Patch apply failed; looping for repair.")
        continue

    audit = await agent(
        prompt=f"""You are `pal-boundary-auditor` at `{ROOT}`.
Inspect `{ROOT}/crates/subpixel-core` (if it exists) and recent workspace changes (`git -C {shlex.quote(str(ROOT))} diff --stat`).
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
            prompt=f"""You are `architect-coordinator` at `{ROOT}`. The previous iteration failed verification:
{last_feedback}

Produce a focused list of disjoint fix tasks (`owned_paths` relative to repo root, non-overlapping) to resolve every error cleanly.""",
            schema=PLAN_SCHEMA,
            role=f"Architect Replan {iteration}",
            workspace="inherit",
        )
        tasks = replan.get("tasks", tasks)

result_summary = {
    "repo_root": str(ROOT),
    "gate": GATE,
    "passed": passed,
    "iterations_used": iterations_used,
    "verify_cmd": VERIFY_CMD,
    "last_feedback": "" if passed else last_feedback[-2000:],
}
print(json.dumps(result_summary, indent=2))
result_summary
