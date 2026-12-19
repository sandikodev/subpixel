# Evaluation Tracker — `sandikodev` (`enigma` Baseline)

Status evaluasi bertahap terhadap kriteria di `main:.openkb/SHARED/poc-evaluation-gates.md`.

---

## Gate 0 — Investigasi Protokol & Hardware Baseline
- **Status:** `PASSED` (2026-12-18)
- [x] Inisialisasi workspace (`subpixel-core`, `subpixel-backend-unix`, `subpixel-mcp`)
- [x] Cek Wayland globals SwayFX `0.5.3` (`wlroots-0.19`) via `gate0-probe`: **53 globals** terdeteksi (`ext_image_copy_capture_manager_v1 v1`, `zwlr_screencopy_manager_v1 v3`, `zwlr_export_dmabuf_manager_v1 v1`, `ext_foreign_toplevel_list_v1 v1`, `zwlr_virtual_pointer_manager_v1 v2`, `zwp_virtual_keyboard_manager_v1 v1`)
- [x] Uji capture 1 frame `1366×768` linear via `wl_shm` (`Xbgr8888`, `4,196,352` bytes) tanpa PNG encode
- [x] Benchmark hashing grid `16×16` (`4.128` tile, 100 iterasi) di Celeron N4020 — **median `1.045 ms`** (`min 0.980 ms`, `p95 1.145 ms`, `< 2.0 ms`)
- [x] Verifikasi `cargo check -p subpixel-core` bersih 100% dari C FFI / dependensi OS (`8/8` unit tests lulus)

---

## Gate 1 — Byte-Delta & Hybrid Structural Grounding (USSG)
- **Status:** `PASSED` (2026-12-18)
- [x] Implementasi `swayipc` (`SwayIpcWindowTree`) & `AT-SPI2` (`AtSpiSemanticSource` via `zbus 6.7` + pruning `!showing` + budget waktu)
- [x] Implementasi rekonsiliasi koordinat + occlusion + segmentasi byte-buffer (`extract_visual_boxes`, `build_ussg`)
- [x] Benchmark `gate1-ussg` mode `Full`: `grounding_compute_ms = 11.10 ms` (`delta 1.30 ms`, `segment 3.48 ms`, `window 1.11 ms`, `semantic 5.21 ms` — `< 25 ms`), payload **`3.202 bytes`** (`< 16 KB`)
- [x] Uji *graceful degradation* (`SUBPIXEL_SEMANTIC_BACKEND=none` → `VisualAndWindow` `6.60 ms`; `SUBPIXEL_WINDOW_BACKEND=none` → `MinimalByteOnly` `5.35 ms`)

---

## Gate 2 — Deterministic Input & Closed-Loop Verification
- **Status:** `PASSED` (2026-12-18)
- [x] Implementasi `zwlr_virtual_pointer_manager_v1` & `zwp_virtual_keyboard_manager_v1` (`WaylandVirtualInputSink`)
- [x] Uji E2E headless Sway + GTK3 (`crates/subpixel-mcp/tests/e2e_headless_sway.py`):
  - Klik tombol GTK: `state_changed`, `verify_ms = 54.2 ms` (`< 100 ms`), `target_region_changed = true`, GTK state `ACTIVATED #1`
  - Klik area kosong: `no_effect` (`dirty_tiles = 0`, `target_region_changed = false`)
  - Fokus + ketik ke `Gtk.Entry`: `state_changed`, GTK menerima `"hello subpixel"`
- [x] Uji guardrails: `OutOfBounds` `(5000, 5000)` diblokir & `SIGUSR1` kill-switch (`KillSwitchEngaged`) aktif

---

## Gate 3 — MCP Server v0.1 + Dataset Transition Recorder
- **Status:** `PASSED` (Community-Ready v0.1, 2026-12-18)
- [x] Ekspos 9 tool (termasuk `screen_capabilities` + MCP annotations) & 4 resource via `subpixel-mcp` (`2025-03-26` / `2024-11-05`)
- [x] Transport parity: `stdio` + Streamable HTTP (`Mcp-Session-Id`, `202 Accepted` notification, `/healthz`, dan Bearer auth `--token` / `--allow-remote`) terverifikasi via `test_mcp_protocol_and_http.py`
- [x] Portabilitas compositor Unix: auto-probe `swayipc` → `hyprland-ipc` (`HyprlandIpcWindowTree`) → `wlr-foreign-toplevel` (`zwlr_foreign_toplevel_manager_v1`) → `MinimalByteOnly`
- [x] Ergonomi komunitas: `scripts/install.sh` terpasang permanen di `~/.local/bin/subpixel-mcp`, subcommand `doctor` / `setup` / `observe`, CI `.github/workflows/ci.yml` (`clippy --locked -- -D warnings`, `13/13` unit tests, commit `ebecc00`), serta terverifikasi live via `doctor` (`READY`, `Full`, `98.51 ms`) dan terdaftar di `agy mcp` dan `codex mcp`
- [x] Merekam `TransitionRecord` JSONL (`5` transisi terekam bersih saat E2E) — *lanjutkan pengumpulan ratusan transisi dari sesi kerja nyata*

---

## Gate 4 — UI-JEPA Training & Lintas Platform
- **Status:** `NEXT`
- [ ] Kumpulkan korpus transisi skala besar & latih predictor **UI-JEPA** (`ort` INT8 / `candle`)
- [ ] Tambah adapter Linux universal (`PipeWire` + `libei`/`reis` + `X11`)
- [ ] Cross-check `subpixel-core` & bangun stub/backend Windows (`DXGI`), macOS (`ScreenCaptureKit`), dan **Redox OS** (`Orbital`)
