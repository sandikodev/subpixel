---
name: subpixel-closed-loop
description: >-
  Run the subpixel-mcp closed-loop multi-agent workflow inside Antigravity CLI
  (`agy`) using `run_workflow` (`workflows/closed_loop_gate.py`) or the headless
  CLI runner (`scripts/agy-closed-loop.sh`), enforcing Gate 0–4 criteria, PAL
  boundaries, and 2-core build serialization.
---

# `subpixel-closed-loop` Skill

Gunakan skill ini saat pengguna meminta menjalankan siklus pengembangan otomatis *closed-loop* pada repositori `subpixel-mcp` di dalam **Antigravity CLI (`agy`)**.

## Aturan Wajib Sebelum Eksekusi

1. Baca kriteria Gate target di [`.openkb/SHARED/poc-evaluation-gates.md`](../../.openkb/SHARED/poc-evaluation-gates.md) dan keputusan arsitektur di [`.openkb/SHARED/decision-log.md`](../../.openkb/SHARED/decision-log.md).
2. **Jangan pernah menjalankan `cargo build` / `cargo test` secara paralel dari banyak subagent** pada edge host seperti `enigma` (2C/2T, 7.6 GiB RAM). Seluruh build & test harus lewat antrean serial tunggal (atau `distrobox` jika tersedia).
3. Pastikan `crates/subpixel-core` tetap 100% *pure Rust* tanpa dependensi OS/C-FFI/MCP.

## Opsi 1 — Jalankan Di Dalam Sesi `agy` via `run_workflow` (Direkomendasikan)

Panggil tool `run_workflow` dengan:
- `ScriptPath`: `/home/dev/projects/personal/subpixel/.openkb/PERSONAL/sandikodev/agy-harness/workflows/closed_loop_gate.py`
- `Description`: `"Run subpixel closed-loop Gate verification"`
- `Cwd`: `/home/dev/projects/personal/subpixel`
- `Args`:
  ```json
  {
    "repo_root": "/home/dev/projects/personal/subpixel",
    "gate": 0,
    "goal": "Implement and verify Gate 0 Wayland probe, linear wl_shm read, and 16x16 tile hash benchmark",
    "max_iterations": 3,
    "verify_cmd": "cargo check --workspace && cargo test --workspace",
    "distrobox_name": "",
    "worker_model": "inherit"
  }
  ```
  *(Isi `"distrobox_name": "subpixel-dev"` jika container Distrobox sesuai `BUILD_RULES.md` sudah dibuat.)*

## Opsi 2 — Jalankan Dari Terminal / `tmux` (Headless `agy --print`)

Untuk eksekusi terpisah / *overnight* di luar sesi interaktif:

```bash
./.openkb/PERSONAL/sandikodev/agy-harness/scripts/agy-closed-loop.sh \
  --gate 0 \
  --max-iters 5 \
  --cmd "cargo check --workspace && cargo test --workspace"
```

Atau dengan isolasi build di Distrobox:

```bash
./.openkb/PERSONAL/sandikodev/agy-harness/scripts/agy-closed-loop.sh \
  --gate 0 \
  --distrobox subpixel-dev \
  --cmd "cargo check --workspace && cargo test --workspace"
```

Log JSONL setiap iterasi otomatis tersimpan di `.openkb/PERSONAL/loop-runs/` (ter-ignore oleh Git).
