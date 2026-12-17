#!/usr/bin/env bash
set -euo pipefail

# Standalone closed-loop runner using Antigravity CLI (`agy --print`).
# Enforces serialized deterministic verification after every agent turn.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
if [[ -n "${SUBPIXEL_ROOT:-}" ]]; then
  ROOT_DIR="$SUBPIXEL_ROOT"
elif [[ -f "$PWD/.openkb/SHARED/poc-evaluation-gates.md" ]]; then
  ROOT_DIR="$PWD"
elif [[ -f "$SCRIPT_DIR/../../../../.openkb/SHARED/poc-evaluation-gates.md" ]]; then
  ROOT_DIR="$(cd "$SCRIPT_DIR/../../../.." && pwd)"
else
  ROOT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
fi
SCHEMA_PATH="$SCRIPT_DIR/gate-verdict.schema.json"
LOG_DIR="$ROOT_DIR/.openkb/PERSONAL/loop-runs"

GATE=0
MAX_ITERS=5
VERIFY_CMD="cargo check --workspace && cargo test --workspace"
DISTROBOX_NAME=""
AGY_MODE="auto"
EFFORT="high"
MODEL=""
GOAL=""
DANGEROUS_SKIP=0

usage() {
  cat <<'EOF'
Usage: scripts/agy-closed-loop.sh [options]

Options:
  --gate <0..4>           Target Gate in .openkb/SHARED/poc-evaluation-gates.md (default: 0)
  --goal <text>           Custom objective for this closed-loop run
  --max-iters <n>         Maximum repair iterations (default: 5)
  --cmd <shell-cmd>       Deterministic verification command (default: cargo check/test)
  --distrobox <name>      Run --cmd inside this Distrobox container (per BUILD_RULES.md)
  --mode <mode>           agy execution mode: auto | accept-edits | plan (default: auto)
  --effort <level>        agy reasoning effort: low | medium | high | xhigh (default: high)
  --model <name>          Optional agy --model override
  --skip-permissions      Pass --dangerously-skip-permissions to agy (use ONLY in sandbox!)
  -h, --help              Show this help
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --gate) GATE="$2"; shift 2 ;;
    --goal) GOAL="$2"; shift 2 ;;
    --max-iters) MAX_ITERS="$2"; shift 2 ;;
    --cmd) VERIFY_CMD="$2"; shift 2 ;;
    --distrobox) DISTROBOX_NAME="$2"; shift 2 ;;
    --mode) AGY_MODE="$2"; shift 2 ;;
    --effort) EFFORT="$2"; shift 2 ;;
    --model) MODEL="$2"; shift 2 ;;
    --skip-permissions) DANGEROUS_SKIP=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *) echo "Unknown option: $1" >&2; usage; exit 1 ;;
  esac
done

command -v agy >/dev/null 2>&1 || { echo "Error: 'agy' CLI not found on PATH." >&2; exit 1; }
command -v jq >/dev/null 2>&1 || { echo "Error: 'jq' is required." >&2; exit 1; }

mkdir -p "$LOG_DIR"
RUN_ID="$(date +%Y%m%d_%H%M%S)_gate${GATE}"
RUN_LOG="$LOG_DIR/${RUN_ID}.jsonl"

if [[ -z "$GOAL" ]]; then
  GOAL="Implement and satisfy all criteria for Gate ${GATE} in .openkb/SHARED/poc-evaluation-gates.md"
fi

LAST_FEEDBACK="Initial iteration. Inspect .openkb/SHARED/poc-evaluation-gates.md (Gate ${GATE}), .openkb/SHARED/decision-log.md, and docs/05-rust-crate-stack-and-research-roadmap.md."

echo "=== subpixel agy closed-loop (${RUN_ID}) ==="
echo "Root:      $ROOT_DIR"
echo "Gate:      $GATE"
echo "Verify:    $VERIFY_CMD"
echo "Distrobox: ${DISTROBOX_NAME:-<host>}"
echo "Log:       $RUN_LOG"

for ((iter=1; iter<=MAX_ITERS; iter++)); do
  echo ""
  echo "--- Iteration $iter / $MAX_ITERS: Invoking agy ---"

  PROMPT=$(cat <<EOF
You are working inside ${ROOT_DIR} on Gate ${GATE} of subpixel.
Objective: ${GOAL}

Rules:
1. Keep crates/subpixel-core 100% pure Rust (zero OS/C-FFI/MCP coupling).
2. Read .openkb/SHARED/poc-evaluation-gates.md and .openkb/SHARED/decision-log.md before editing.
3. Make clean, minimal, verifiable changes. Do not fake tests or relax assertions.
4. When done editing, return JSON matching the schema with status READY_FOR_VERIFY (or BLOCKED / NEEDS_HUMAN if genuinely blocked).

Deterministic verification command that will run right after your turn:
${VERIFY_CMD}

Feedback from previous step:
${LAST_FEEDBACK}
EOF
)

  AGY_ARGS=(
    --print "$PROMPT"
    --project "$ROOT_DIR"
    --mode "$AGY_MODE"
    --effort "$EFFORT"
    --output-format json
    --json-schema "$SCHEMA_PATH"
  )
  if [[ -n "$MODEL" ]]; then
    AGY_ARGS+=(--model "$MODEL")
  fi
  if [[ "$DANGEROUS_SKIP" -eq 1 ]]; then
    AGY_ARGS+=(--dangerously-skip-permissions)
  fi

  AGY_JSON_OUT="$(mktemp)"
  set +e
  agy "${AGY_ARGS[@]}" >"$AGY_JSON_OUT" 2>"${AGY_JSON_OUT}.err"
  AGY_RC=$?
  set -e

  if [[ "$AGY_RC" -ne 0 ]]; then
    echo "agy exited with code $AGY_RC:" >&2
    cat "${AGY_JSON_OUT}.err" >&2 || true
    rm -f "$AGY_JSON_OUT" "${AGY_JSON_OUT}.err"
    exit "$AGY_RC"
  fi

  AGENT_STATUS="$(jq -r '(.structured_output.status // .result.status // .status // "READY_FOR_VERIFY")' "$AGY_JSON_OUT" 2>/dev/null || echo "READY_FOR_VERIFY")"
  AGENT_SUMMARY="$(jq -r '(.structured_output.summary // .result.summary // .summary // .result // "")' "$AGY_JSON_OUT" 2>/dev/null || cat "$AGY_JSON_OUT")"
  echo "Agent status: $AGENT_STATUS"
  echo "Summary: $AGENT_SUMMARY"

  if [[ "$AGENT_STATUS" == "BLOCKED" || "$AGENT_STATUS" == "NEEDS_HUMAN" ]]; then
    jq -n --argjson iter "$iter" --arg status "$AGENT_STATUS" --arg summary "$AGENT_SUMMARY" \
      '{iter: $iter, phase: "agent", status: $status, summary: $summary}' >>"$RUN_LOG"
    rm -f "$AGY_JSON_OUT" "${AGY_JSON_OUT}.err"
    echo "Stopping loop as requested by agent status: $AGENT_STATUS"
    exit 2
  fi

  echo "--- Iteration $iter / $MAX_ITERS: Running serialized verification ---"
  VERIFY_OUT_FILE="$(mktemp)"
  set +e
  if [[ -n "$DISTROBOX_NAME" ]]; then
    (cd "$ROOT_DIR" && distrobox enter "$DISTROBOX_NAME" -- bash -lc "$VERIFY_CMD") >"$VERIFY_OUT_FILE" 2>&1
  else
    (cd "$ROOT_DIR" && bash -lc "$VERIFY_CMD") >"$VERIFY_OUT_FILE" 2>&1
  fi
  VERIFY_RC=$?
  set -e

  VERIFY_TAIL="$(tail -n 120 "$VERIFY_OUT_FILE")"
  jq -n \
    --argjson iter "$iter" \
    --arg agent_status "$AGENT_STATUS" \
    --arg summary "$AGENT_SUMMARY" \
    --argjson verify_rc "$VERIFY_RC" \
    --arg verify_tail "$VERIFY_TAIL" \
    '{iter: $iter, agent_status: $agent_status, summary: $summary, verify_rc: $verify_rc, verify_tail: $verify_tail}' >>"$RUN_LOG"

  rm -f "$AGY_JSON_OUT" "${AGY_JSON_OUT}.err" "$VERIFY_OUT_FILE"

  if [[ "$VERIFY_RC" -eq 0 ]]; then
    echo ""
    echo "✅ Gate $GATE verification PASSED on iteration $iter!"
    echo "Audit log: $RUN_LOG"
    exit 0
  fi

  echo "❌ Verification failed (exit $VERIFY_RC). Feeding output to next iteration..."
  LAST_FEEDBACK="Verification command failed with exit code ${VERIFY_RC}:
\`\`\`
${VERIFY_TAIL}
\`\`\`"
done

echo ""
echo "❌ Reached max iterations ($MAX_ITERS) without passing Gate $GATE."
echo "Audit log: $RUN_LOG"
exit 1
