# Closed-Loop Agent Programs (`agy` / Antigravity CLI)

Repositori ini menyediakan **dua program eksekusi *closed-loop*** yang siap dipakai langsung bersama **Antigravity CLI (`agy`)** untuk mengimplementasikan dan memverifikasi Gate 0–4 pada [`.openkb/SHARED/poc-evaluation-gates.md`](../.openkb/SHARED/poc-evaluation-gates.md):

---

## 1. In-Session Multi-Agent Workflow (`run_workflow`)

File: [`workflows/closed_loop_gate.py`](./workflows/closed_loop_gate.py) (disertai skill di [`skills/subpixel-closed-loop/SKILL.md`](./skills/subpixel-closed-loop/SKILL.md)).

**Alur kerja otomatisnya:**
1. **`architect-coordinator`** membaca target Gate dan memecah task dengan `owned_paths` terpisah.
2. **Parallel Coding Workers** (`workspace="branch"`) mengerjakan modul masing-masing secara terisolasi dan mengembalikan patch `git diff`.
3. **Serialized Apply + Audit + Verify:** Patch diterapkan berurutan ke workspace utama, diaudit oleh `pal-boundary-auditor` (`subpixel-core` harus bebas OS/C-FFI), lalu diuji oleh 1 runner build/test serial (`verify_cmd`, opsional di dalam Distrobox).
4. **Auto-Repair Loop:** Jika audit atau `verify_cmd` gagal, error persis dikembalikan ke iterasi berikutnya hingga lulus atau `max_iterations` tercapai.

Cara memicu saat membuka `agy` di folder repo ini:
> *"Jalankan skill `subpixel-closed-loop` untuk Gate 0."*

---

## 2. Headless CLI Runner (`scripts/agy-closed-loop.sh`)

File: [`scripts/agy-closed-loop.sh`](./scripts/agy-closed-loop.sh) + [`scripts/gate-verdict.schema.json`](./scripts/gate-verdict.schema.json).

Menjalankan loop deterministik di terminal / `tmux` menggunakan `agy --print --output-format json --json-schema ...` (jalankan dari root repo `subpixel` saat branch ini di-mount ke `.openkb/PERSONAL/sandikodev`):

```bash
# Contoh Gate 0 (host langsung)
./.openkb/PERSONAL/sandikodev/agy-harness/scripts/agy-closed-loop.sh \
  --gate 0 \
  --max-iters 5 \
  --cmd "cargo check --workspace && cargo test --workspace"

# Contoh Gate 0 (kompilasi di container Distrobox sesuai BUILD_RULES.md)
./.openkb/PERSONAL/sandikodev/agy-harness/scripts/agy-closed-loop.sh \
  --gate 0 \
  --distrobox subpixel-dev \
  --cmd "cargo check --workspace && cargo test --workspace"
```

Setiap iterasi mencatat ringkasan agen, kode keluar verifikasi, dan *tail* log build ke `.openkb/PERSONAL/loop-runs/*.jsonl` (otomatis ter-ignore dari Git).
