# Evaluation Tracker — `sandikodev` (`enigma` Baseline)

Status evaluasi bertahap terhadap kriteria di `main:.openkb/SHARED/poc-evaluation-gates.md`.

---

## Gate 0 — Investigasi Protokol & Hardware Baseline
- **Status:** `READY TO START`
- [ ] Inisialisasi workspace minimal (`subpixel-core`, `subpixel-backend-unix`, `subpixel-mcp`)
- [ ] Cek Wayland globals SwayFX `0.5.3` (`wlroots-0.19`) via PoC Rust (`wayland-info` tidak terpasang di host)
- [ ] Uji capture 1 frame `1366×768` linear via `wl_shm` (`copy_with_damage`)
- [ ] Benchmark hashing grid `16×16` (`4.128` tile) di Celeron N4020 — target `< 2.0 ms`
- [ ] Verifikasi `cargo check -p subpixel-core` bersih dari C FFI / dependensi OS

**Catatan Hasil Pengukuran:**
- *(Akan diisi hasil benchmark aktual setelah PoC Fase 0 dijalankan)*

---

## Gate 1 — Byte-Delta & Hybrid Structural Grounding (USSG)
- **Status:** `PENDING`
- [ ] Implementasi `swayipc` / `ext-foreign-toplevel-list` (`WindowTreeSource`)
- [ ] Implementasi `zbus` + `atspi` (`SemanticTreeSource`) + tes *lazy-init* Chrome
- [ ] Implementasi rekonsiliasi koordinat + occlusion + segmentasi byte-buffer
- [ ] Benchmark pembentukan USSG inkremental `< 25 ms` & payload `< 16 KB`
- [ ] Uji *graceful degradation* (`AT-SPI2` mati → `CapabilityManifest` `VisualAndWindow` / `MinimalByteOnly`)

---

## Gate 2 — Deterministic Input & Closed-Loop Verification
- **Status:** `PENDING`
- [ ] Implementasi `zwlr_virtual_pointer_manager_v1` & `zwp_virtual_keyboard_manager_v1`
- [ ] Implementasi fallback `/dev/uinput` (`EV_ABS`) & `libei`/`reis`
- [ ] Verifikasi *closed-loop* klik/ketik di headless Sway `< 100 ms` (`state_changed` / `no_effect` / `occluded`)
- [ ] Uji guardrails (*Protected Windows*, `SIGUSR1` kill-switch, out-of-bounds clamping)

---

## Gate 3 — MCP Server v0.1 + Dataset Transition Recorder
- **Status:** `PENDING`
- [ ] Ekspos 5+ tool inti via `rmcp` (`stdio` + loopback *Streamable HTTP*)
- [ ] Uji end-to-end dengan `agy` / `opencode` (0 screenshot PNG) pada Browser + Terminal + app uji
- [ ] Kumpulkan dataset transisi `(USSG_t + patch_t, action_t, USSG_{t+1} + patch_{t+1})`

---

## Gate 4 — UI-JEPA & Lintas Platform
- **Status:** `PENDING`
- [ ] Latih & evaluasi prototype **UI-JEPA** (*dual-branch encoder* + *action-conditioned predictor*)
- [ ] Benchmark inference lokal (`ort` INT8 / `candle`) `< 50 ms` atau remote worker `< 80 ms`
- [ ] Cross-check `subpixel-core` ke Windows, macOS, dan `x86_64-unknown-redox`
