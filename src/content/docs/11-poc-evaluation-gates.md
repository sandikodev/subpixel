---
title: "Gate Evaluasi PoC (Fase 0–4)"
description: "Kriteria lulus objektif (latensi, akurasi, payload, keamanan) tiap fase PoC subpixel."
section: "openkb"
order: 11
badge: "OpenKB"
---

Dokumen ini menjadi tolok ukur objektif (*pass/fail*) untuk mengevaluasi progres `subpixel` secara bertahap. Sebuah fase dianggap **lulus** hanya bila seluruh kriteria terukurnya terpenuhi.

> **Status Terkini (`2026-12-19`, host `enigma` / SwayFX `0.5.3`):** **Gate 0, Gate 1, Gate 2, dan Gate 3 `PASSED` (Community-Ready v0.1)** — commit [`6d32824`](https://github.com/sandikodev/subpixel/commit/6d32824) & [`ebecc00`](https://github.com/sandikodev/subpixel/commit/ebecc00). Rincian kronologi, artifak kode lengkap, angka benchmark aktual, dan batasan jujur menuju Gate 4 diarsipkan di **[13 — Arsip Progres, Artifak Kode & Audit Evaluasi PoC](../13-poc-progress-and-audit-log/)**.

| Gate | Status | Ringkasan Hasil Terukur |
|---|---|---|
| **Gate 0 — Protokol & Hardware Baseline** | `PASSED` | 53 Wayland globals; `wl_shm` `1366×768` (`4,196,352 B`); median tile-hash **`1.045 ms`** (`< 2.0 ms`); `subpixel-core` pure Rust (`8/8` unit test) |
| **Gate 1 — Byte-Delta & Hybrid USSG** | `PASSED` | Mode `Full` **`11.10 ms`** (`< 25 ms`), payload **`3,202 B`** (`< 16 KB`), `14` nodes; degradasi `VisualAndWindow` (`6.60 ms`) & `MinimalByteOnly` (`5.35 ms`); fallback `hyprland-ipc` & `wlr-foreign-toplevel` |
| **Gate 2 — Input & Closed-Loop Verify** | `PASSED` | E2E headless Sway + GTK3: klik tombol `state_changed` (`ACTIVATED #1`), ketik entry `"hello subpixel"`, area kosong `no_effect` (`dirty_tiles: 0`), guardrail `OutOfBounds` + `SIGUSR1` aktif |
| **Gate 3 — MCP v0.1 & Harness Readiness** | `PASSED` *(Community-Ready v0.1)* | MCP `2025-03-26`/`2024-11-05`, **9 tools** (termasuk `screen_capabilities` + annotations) & **4 resources** via `stdio` + Streamable HTTP (`Mcp-Session-Id`, `202`, `/healthz`, Bearer auth); `doctor`/`setup`/`observe`; `scripts/install.sh`; CI (`clippy -D warnings`) hijau; terdaftar live di `agy` & `codex` *(korpus transisi jangka panjang masih berlanjut)* |
| **Gate 4 — UI-JEPA & Lintas OS** | `NEXT` | Training neural `UI-JEPA` (`ort`/`candle`), backend PipeWire/`libei`/X11, Windows (`DXGI`), macOS (`ScreenCaptureKit`), & Redox OS (`Orbital`) |

---

## Gate 0 — Investigasi Protokol & Hardware Baseline

**Target PoC:** CLI Rust kecil di `enigma` (atau host Unix baseline) untuk membaca frame & menguji hashing tile.

| Metrik / Uji | Target Lulus | Cara Verifikasi |
|---|---|---|
| **Wayland Registry Probe** | Menginventarisasi seluruh global Wayland aktif tanpa `wayland-info` eksternal | Output JSON daftar `ext_image_copy_capture_manager_v1`, `zwlr_screencopy_manager_v1`, `zwlr_export_dmabuf_manager_v1`, `zwlr_virtual_pointer_manager_v1`, `zwp_virtual_keyboard_manager_v1` |
| **Linear Frame Acquisition** | Membaca 1 frame `1366×768` linear via `wl_shm` / `copy_with_damage` | Dump statistik byte `BGRA8` tanpa panic & tanpa encode PNG |
| **Tile Hashing (16×16)** | Latensi hashing `4.128` tile di Celeron N4020 **`< 2.0 ms`** (median) | Benchmark 100 frame berturut-turut (`cargo bench` / CLI timing) |
| **Clean Core Boundary** | `subpixel-core` compile sukses tanpa dependensi Wayland/DRM/C FFI | `cargo check -p subpixel-core` (plus target cross-check) |

---

## Gate 1 — Byte-Delta & Hybrid Structural Grounding (USSG)

**Target PoC:** Fusi `FrameSource` + `WindowTreeSource` + `SemanticTreeSource` menjadi JSON **USSG** dengan *graceful degradation*.

| Metrik / Uji | Target Lulus | Cara Verifikasi |
|---|---|---|
| **Latensi End-to-End USSG** | Pembentukan USSG inkremental **`< 25 ms`** (fokus window aktif) | Benchmark pada Chrome, Kitty, Helix, dan overlay (`waybar`/`rofi`) |
| **Akurasi Grounding Koordinat** | Seluruh elemen klik uji di dalam `window_rect` terverifikasi terhadap kontur byte | Uji silang koordinat `AT-SPI2` vs `ByteFrameDelta.candidate_boxes` |
| **Degradasi Halus (*No-Panic*)** | Tetap menghasilkan USSG valid saat `AT-SPI2` dimatikan atau `WindowTreeSource = None` | Tes paksa via `SUBPIXEL_*` override dan cek `CapabilityManifest` |
| **Efisiensi Payload** | Snapshot USSG fokus window **`< 16 KB`** JSON (vs ratusan KB PNG) | Pengukuran ukuran payload JSON |

---

## Gate 2 — Deterministic Input & Closed-Loop Verification

**Target PoC:** Eksekusi pointer & keyboard yang memverifikasi dampak nyatanya lewat byte delta.

| Metrik / Uji | Target Lulus | Cara Verifikasi |
|---|---|---|
| **Headless / Isolated E2E** | Klik tombol uji & ketik teks di app uji dalam *nested/headless* Sway | 100% sukses tanpa mengganggu workspace utama user |
| **Loop Verification Latency** | Klik → tunggu *damage* → evaluasi delta **`< 100 ms`** untuk UI lokal | Timestamp pre-input hingga `state_changed` |
| **Deteksi Kegagalan Nyata** | Mengembalikan `no_effect` bila klik area kosong, dan `occluded` bila tertutup popup | Skenario tes terotomasi dengan overlay blocker |
| **Guardrails Aktif** | Blokir akses/klik ke *Protected Window*, clamping out-of-bounds, `SIGUSR1` freeze | Tes red-team otomatis |

---

## Gate 3 — MCP Server v0.1 + Dataset Transition Recorder

**Target PoC:** Agen teks (`agy` / `opencode`) menyelesaikan tugas desktop multi-langkah dengan **0 screenshot**.

| Metrik / Uji | Target Lulus | Cara Verifikasi |
|---|---|---|
| **Tugas Lintas-Window** | Agen menyelesaikan minimal 1 skenario Browser + Terminal atau tabel form tanpa gambar | Trace sesi MCP `stdio` + audit log JSONL |
| **Transport Parity** | Berfungsi di `stdio` dan *Streamable HTTP* (loopback) | Uji koneksi via klien MCP lokal |
| **JEPA Transition Dataset** | Minimal ratusan pasangan `(USSG_t + patch_t, action_t, USSG_{t+1} + patch_{t+1})` terekam bersih | Validasi skema dataset & sanitasi PII/rahasia |

---

## Gate 4 — Integrasi UI-JEPA & Ekspansi Lintas OS

**Target PoC:** Predictor laten aktif + portabilitas backend lintas platform.

| Metrik / Uji | Target Lulus | Cara Verifikasi |
|---|---|---|
| **JEPA Anomaly/No-Op Detection** | Error prediksi $\mathcal{E}(s_{t+1}, \hat{s}_{t+1})$ membedakan *expected transition* vs *unexpected popup* lebih baik dari baseline heuristik | Evaluasi hold-out dataset transisi Fase 3 |
| **Edge Inference Latency** | Skor lokal (`ort` INT8 / `candle` pure-Rust) **`< 50 ms`** di edge host atau offload LAN `< 80 ms` | Profiling runtime |
| **Kompilasi Lintas-Target** | `subpixel-core` lulus check di Linux/BSD, Windows, macOS, dan `x86_64-unknown-redox` | CI / cross-check matrix |
