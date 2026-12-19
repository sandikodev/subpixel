---
title: "Arsip Progres, Artifak & Audit Evaluasi PoC"
description: "Catatan jujur kronologi pengerjaan, persentase capaian nyata vs visi docs/01–10, inventaris artifak kode, dan hasil evaluasi terukur Gate 0–3 (Community-Ready v0.1)."
section: "openkb"
order: 13
badge: "Audit Log"
---

Dokumen ini adalah **arsip audit jujur** dari progres implementasi **`subpixel`**—mencatat **kapan** tiap bagian dikerjakan, **sejauh mana** progres aktual dibanding visi penuh di `docs/01`–`10`, **artifak kode** apa saja yang benar-benar ada di repositori, serta **hasil evaluasi terukur** beserta batasannya.

---

## 1. Penilaian Progres Jujur (Per 19 Desember 2026)

| Perspektif Pengukuran | Estimasi Tuntas | Keterangan Faktual |
|---|---:|---|
| **PoC Single-Host & Harness Community-Ready (`Gate 0 – Gate 3`)** | **~95%** | Persepsi byte-buffer nyata, USSG multi-compositor (`swayipc`, `hyprland-ipc`, `wlr-foreign-toplevel`), injeksi input Wayland, guardrails, MCP `2025-03-26`/`2024-11-05` (`stdio` + Streamable HTTP dengan Bearer auth), CLI `doctor`/`setup`/`observe`, `scripts/install.sh`, CI strict (`clippy -D warnings`), dan registrasi live di `agy` & `codex` sudah selesai. Sisa kecil adalah pengumpulan ratusan/ribuan `TransitionRecord` nyata dari sesi agen jangka panjang dan uji manual konfigurasi OpenCode v2.6.3. |
| **Keseluruhan Visi (`docs/01`–`10`)** | **~32% – 38%** | Core pure-Rust, jalur Wayland `wlroots` lintas-compositor, serta packaging/protokol harness komunitas sudah solid. Sisa ~62–68% adalah backend OS lain (`PipeWire/libei`, `X11`, `Windows`, `macOS`, `Redox OS`), training neural `UI-JEPA`, TLS/mTLS & redaksi PII tingkat produksi, serta adapter non-MCP (`daemon`/`SDK`). |

### Breakdown Per Lapisan

| Area di `docs/` | Progres | Status Implementasi Nyata | Yang Belum Dikerjakan |
|---|---:|---|---|
| **Riset, PAL & Core Engine** (`docs/01`, `02`, `05`, `subpixel-core`) | **~75%** | 10 dokumen spec + 4 trait PAL pure Rust; tile hash `16×16` (`1.045 ms`); segmentasi kontras; USSG + occlusion + graceful degradation; guardrails; **0 warning Clippy**. | Zero-copy GPU `DMA-BUF` + detile (`01`), `ext-image-copy-capture-v1` aktif, multi-monitor lanjut. |
| **MCP Server, CLI & Transport** (`docs/04`, `07`, `subpixel-mcp`) | **~85%** | MCP `2025-03-26` / `2024-11-05`, **9 tools** (dengan annotations) & **4 resources**; `stdio` + Streamable HTTP (`Mcp-Session-Id`, `202`, `/healthz`, CORS, `DELETE`, `--allow-remote` + constant-time Bearer token); CLI `doctor`/`setup`/`observe`; `scripts/install.sh`; CI hijau. | mTLS native, redaksi PII & audit logger persisten terenkripsi (`07`), notifikasi streaming SSE/push. |
| **Backend Unix** (`docs/05`, `08`, `09`, `subpixel-backend-unix`) | **~40%** | Jalur Wayland `wlroots` (`wlr-screencopy` + `wlr-virtual-pointer`/`keyboard`) dengan auto-probe `swayipc` → **`hyprland-ipc`** → **`wlr-foreign-toplevel`** → `MinimalByteOnly` + `AT-SPI2` (`zbus`). | `PipeWire` + `ashpd` Portal & `libei`/`reis` (GNOME/KDE), `X11` (`x11rb`), `/dev/uinput`, matriks FreeBSD/OpenBSD/NetBSD. |
| **UI-JEPA Decision Engine** (`docs/03`) | **~15%** | Skema `TransitionRecord`, encoder laten 32-dimensi deterministik, scoring target & evaluator `state_changed` vs `no_effect`. | Pengumpulan korpus transisi skala besar, training Dual-Branch Encoder + Action-Conditioned Predictor, inferensi neural `ort`/`candle`/`burn`. |
| **OS Lain & Adapter Non-MCP** (`docs/05`, `08`, `10`) | **0% kode** | Arsitektur trait & taksonomi sudah dipetakan di dokumentasi. | Implementasi `subpixel-backend-windows` (`DXGI`), `subpixel-backend-macos` (`ScreenCaptureKit`), `subpixel-backend-redox` (`Orbital`), serta `subpixel-daemon` / SDK. |

---

## 2. Kronologi Pengerjaan (Berdasarkan Riwayat Git)

### 18 Desember 2026 (`+0700` / WIB) — Gelombang 1: Riset Arsitektur & Taksonomi (`00:19 – 01:29`)
* [`3bfbe49`](https://github.com/sandikodev/subpixel/commit/3bfbe49) (`00:19:37`) — Inisiasi riset awal (`docs/01`–`06`), primer komunitas, maskot visual (`assets/`), dan template GitHub.
* [`c8c05f3`](https://github.com/sandikodev/subpixel/commit/c8c05f3) (`00:29:47`) — Dekoupling dokumen transport dari gateway eksternal agar fokus pada `subpixel-mcp` mandiri (`docs/07`).
* [`f3d1c90`](https://github.com/sandikodev/subpixel/commit/f3d1c90) (`00:46:25`) — Desain **Platform Abstraction Layer (PAL)** lintas platform, *zero-config auto-probe*, *graceful degradation*, dan kompatibilitas **Redox OS** (`docs/08`).
* [`65186e6`](https://github.com/sandikodev/subpixel/commit/65186e6) (`01:17:35`) — Pemetaan **taksonomi 7 lapis OS/Display** (Linux/BSD DE/WM, Windows, macOS, Redox OS) beserta capability matrix (`docs/09`).
* [`9dad5a3`](https://github.com/sandikodev/subpixel/commit/9dad5a3) (`01:29:30`) — Kajian lanskap *computer use* industri, studi alur kerja marketing/marketplace, dan pemisahan engine inti dari socket MCP (`docs/10`).

### 18 Desember 2026 — Gelombang 2: OpenKB, Closed-Loop Harness & Portal Publik (`01:49 – 03:18`)
* [`8409dd0`](https://github.com/sandikodev/subpixel/commit/8409dd0) (`01:49:20`) — Penetapan `.openkb/SHARED/` (*evaluation gates* Gate 0–4 & blueprint closed-loop agentic) dan konvensi orphan branch `openkb/<username>`.
* [`6fb02a3`](https://github.com/sandikodev/subpixel/commit/6fb02a3) (`01:50:27`, branch `openkb/sandikodev`) — Inisialisasi `evaluation-tracker.md` dan alur kerja personal.
* [`9f9620b`](https://github.com/sandikodev/subpixel/commit/9f9620b) → [`cfa83bc`](https://github.com/sandikodev/subpixel/commit/cfa83bc) → [`ac68020`](https://github.com/sandikodev/subpixel/commit/ac68020) (`01:57 – 02:07`) — Penamaan proyek menjadi **`subpixel`** dan pemindahan script harness agen personal ke orphan branch `openkb/sandikodev`.
* [`c1585e9`](https://github.com/sandikodev/subpixel/commit/c1585e9) → [`dc01afc`](https://github.com/sandikodev/subpixel/commit/dc01afc) (`02:42 – 02:51`, branch `gh-pages`) — Peluncuran situs landing & portal dokumentasi Astro 7.5 + Tailwind 4.3.
* [`044e783`](https://github.com/sandikodev/subpixel/commit/044e783) (`03:18:50`, branch `openkb/sandikodev`) — Isolasi worktree agen di `.openkb/PERSONAL/worktrees/`.

### 18 Desember 2026 — Gelombang 3: Implementasi Rust Workspace & Verifikasi Gate 0–3 (`03:20 – 17:12`)
* [`13bddc8`](https://github.com/sandikodev/subpixel/commit/13bddc8) (`16:52:01`, branch `openkb/sandikodev`) — Pencatatan metrik aktual Gate 0–3 ke `evaluation-tracker.md`.
* [`e00ac21`](https://github.com/sandikodev/subpixel/commit/e00ac21) (`16:52:05`, branch `main`) — Implementasi awal **26 file (`+5,834` baris)**: `subpixel-core`, `subpixel-backend-unix`, `subpixel-mcp`, serta test E2E `e2e_headless_sway.py`.
* [`8c7b161`](https://github.com/sandikodev/subpixel/commit/8c7b161) (`17:12`, branch `gh-pages`) — Sinkronisasi awal halaman audit Gate 0–3 ke situs publik.

### 18–19 Desember 2026 — Gelombang 4: Harness Readiness, Multi-Compositor, Security & Strict CI
* [`6d32824`](https://github.com/sandikodev/subpixel/commit/6d32824) (branch `main`) & [`b9ddeec`](https://github.com/sandikodev/subpixel/commit/b9ddeec) (branch `openkb/sandikodev`):
  * Tambah backend compositor **`HyprlandIpcWindowTree`** (`hypr_tree.rs`) dan generic **`WlrForeignToplevelWindowTree`** (`wayland_toplevel.rs`) + auto-probe berurutan di `probe.rs`.
  * Upgrade **`subpixel-mcp`**: negosiasi protokol MCP `2025-03-26`/`2024-11-05`, `instructions`, tool ke-9 **`screen_capabilities`**, MCP annotations, Streamable HTTP (`Mcp-Session-Id`, `202 Accepted`, `/healthz`, CORS, `DELETE`, `--allow-remote` + constant-time Bearer auth), subcommand CLI **`doctor [--json]`**, **`setup`**, **`observe`**, **`serve`**, serta **`scripts/install.sh`**, **`test_mcp_protocol_and_http.py`**, dan **`.github/workflows/ci.yml`** (CI run **GREEN ✓**).
* [`ebecc00`](https://github.com/sandikodev/subpixel/commit/ebecc00) (branch `main`, **19 Desember 2026**):
  * Bersihkan seluruh 14 peringatan Clippy lintas `subpixel-core`, `subpixel-backend-unix`, dan `subpixel-mcp` (`as_chunks`, `let`-chain, `collapsible_match`, `manual_range_contains`) dan aktifkan **`--locked -- -D warnings`** di CI.

---

## 3. Inventaris Artifak Kode (`main` @ [`ebecc00`](https://github.com/sandikodev/subpixel/tree/ebecc00))

Total artifak kode, skrip, CI, dan test otomatis: **26 file / `6,686` baris**.

### Workspace, Installer & CI

| File | Baris | Peran |
|---|---:|---|
| [`Cargo.toml`](https://github.com/sandikodev/subpixel/blob/ebecc00/Cargo.toml) | 13 | Workspace root (edition `2024`, `v0.1.0`, MIT) untuk 3 crate |
| [`.github/workflows/ci.yml`](https://github.com/sandikodev/subpixel/blob/ebecc00/.github/workflows/ci.yml) | 40 | CI (`subpixel-core` standalone check, `rustfmt`, `clippy --locked -- -D warnings`, `cargo test --locked`, build release) |
| [`scripts/install.sh`](https://github.com/sandikodev/subpixel/blob/ebecc00/scripts/install.sh) | 32 | Build release, install ke `~/.local/bin/subpixel-mcp`, jalankan `doctor` & cetak snippet `setup` |

### `subpixel-core` (100% Pure Rust, nol C FFI)

| File | Baris | Peran & Simbol Utama |
|---|---:|---|
| `frame.rs` | 128 | `PixelFormat` (`Bgra8`, `Bgrx8`, `Rgba8`, `Rgbx8`), `Rect`, `LinearFrameSlice`, `OwnedLinearFrame` |
| `delta.rs` | 361 | `TileHasher` (row-major 64-byte band mixer, `16×16`, `as_chunks::<8>`), `compute_frame_stats`, `DirtyTile`, `ByteFrameDelta` |
| `pal.rs` | 123 | 4 PAL traits (`FrameSource`, `InputSink`, `WindowTreeSource`, `SemanticTreeSource`), `CapabilityManifest` |
| `segment.rs` | 330 | `extract_visual_boxes`, `inspect_patch`, `region_edge_score`, `PatchInspection` |
| `ussg.rs` | 336 | `build_ussg`, `diff_ussg`, `find_occluding_surface`, `ScreenSceneGraph`, `UssgNode` |
| `guardrails.rs` | 226 | `GuardrailEngine`, `GuardrailConfig` (proteksi `swaylock`/`pinentry`/`KeePassXC`/`1password`/`bitwarden`, `20` aksi/detik) |
| `jepa.rs` | 349 | `LATENT_DIM = 32`, `encode_latent_state`, `predict_next_latent`, `score_candidate_actions`, `evaluate_transition`, `TransitionRecord` |
| `lib.rs` | 24 | Public re-export core API |

### `subpixel-backend-unix` (Wayland `wlroots` + Sway/Hyprland/Foreign-Toplevel + AT-SPI2)

| File | Baris | Peran & Simbol Utama |
|---|---:|---|
| `wayland_probe.rs` | 653 | `probe_wayland_globals`, `capture_wl_shm_frame` (`Argb8888`/`Xrgb8888`/`Abgr8888`/`Xbgr8888`), `WaylandScreencopyFrameSource`, `run_gate0_probe` |
| `sway_tree.rs` | 173 | `SwayIpcWindowTree` (`WindowTreeSource` + fractional scale & output bounds) |
| `hypr_tree.rs` | 190 | `HyprlandIpcWindowTree` (`WindowTreeSource` via `j/clients`, `j/activewindow`, `j/monitors` + unit test) |
| `wayland_toplevel.rs` | 181 | `WlrForeignToplevelWindowTree` via `zwlr_foreign_toplevel_manager_v1` (Labwc, River, Wayfire, Sway, Hyprland) |
| `atspi_tree.rs` | 197 | `AtSpiSemanticSource` via `zbus 6.7` (app hint, pruning `!showing`, budget `18 ms`) |
| `wayland_input.rs` | 523 | `WaylandVirtualInputSink` (`zwlr_virtual_pointer_manager_v1` + `zwp_virtual_keyboard_manager_v1` + keymap US embedded) |
| `probe.rs` | 246 | `probe_unix_platform()` (`SUBPIXEL_WINDOW_BACKEND=auto\|none\|swayipc\|hyprland\|wlr-foreign-toplevel`) |
| `lib.rs`, `bin/gate0_probe.rs`, `bin/gate1_ussg.rs` | 135 | Re-export backend & CLI benchmark Gate 0 / Gate 1 |

### `subpixel-mcp` & Pengujian Otomatis

| File | Baris | Peran & Simbol Utama |
|---|---:|---|
| `engine.rs` | 689 | `SubpixelEngine` (orkestrasi observe → capabilities → predict → guardrail → input → verify byte delta → record JSONL) |
| `mcp.rs` | 355 | JSON-RPC 2.0 handler (`2025-03-26`/`2024-11-05`), **9 tools** (dengan annotations), **4 resources**, notification handling |
| `main.rs` | 832 | CLI `serve`/`doctor`/`setup`/`observe`, `stdio` + Streamable HTTP (`Mcp-Session-Id`, `/healthz`, Bearer auth, `--allow-remote`), `SIGUSR1` |
| `tests/e2e_headless_sway.py` | 303 | Uji E2E closed-loop dalam `WLR_BACKENDS=headless sway` + aplikasi GTK3 nyata |
| `tests/test_mcp_protocol_and_http.py` | 247 | Uji `doctor --json`, `setup`, MCP `2025-03-26` surface, & HTTP Bearer auth (`401`/`200`/`202`) |

---

## 4. Hasil Evaluasi & Verifikasi Nyata (`ebecc00`, 19 Desember 2026)

Lingkungan uji baseline: **`enigma`** — Arch Linux (`7.2.9-zen1-1-zen`), **SwayFX `0.5.3`** (`wlroots-0.19`), Intel Celeron N4020 (2C/2T), UHD Graphics 600.

### 4.1 Kualitas Kode & Unit Test
* `cargo fmt --all -- --check`: **0 diff**.
* `cargo clippy --workspace --all-targets --locked -- -D warnings`: **0 warnings, 0 errors**.
* `cargo test --workspace --locked`: **`13 passed; 0 failed`** (`subpixel-core`: 8, `subpixel-backend-unix`: 1, `subpixel-mcp`: 4).
* GitHub Actions CI (`main@6d32824`): **GREEN ✓** (`1m48s`); Pages deploy (`gh-pages@8c7b161`): **GREEN ✓** (`36s`).

### 4.2 Gate 0 & Gate 1 (Benchmark Live SwayFX `0.5.3` / `wayland-1`)
* **Wayland Registry (`gate0-probe`):** **`53` globals**, termasuk `ext_image_copy_capture_manager_v1 (v1)`, `zwlr_screencopy_manager_v1 (v3)`, `zwlr_export_dmabuf_manager_v1 (v1)`, `ext_foreign_toplevel_list_v1 (v1)`, `zwlr_virtual_pointer_manager_v1 (v2)`, `zwp_virtual_keyboard_manager_v1 (v1)`.
* **Tile Hashing (`16×16` = `4,128` tile, 100 iterasi):** median **`1.045 ms`** (`min 0.980 ms`, `p95 1.145 ms`, `max 1.378 ms`; turun dari `7.224 ms` sebelum optimasi row-major cache-friendly).
* **Hybrid USSG (`gate1-ussg`):**
  * `Full` (`swayipc` + `at-spi2`): **`11.10 ms`** (`delta 1.30 ms`, `segment 3.48 ms`, `window 1.11 ms`, `semantic 5.21 ms` setelah pruning `!showing` dari `67.59 ms`), payload **`3,202` bytes**, `14` nodes.
  * Fallback generic **`SUBPIXEL_WINDOW_BACKEND=wlr-foreign-toplevel`**: terverifikasi `Full` live (`wlr-screencopy(wl_shm)` + `wlr-foreign-toplevel` + `at-spi2(zbus)` + `wlr-virtual-pointer+keyboard`, `delta_ms: 1.69 ms`, `grounding_compute_ms: 31.01 ms`).
  * Mode terdegradasi: `VisualAndWindow` (**`6.60 ms`**, `2,777` bytes) & `MinimalByteOnly` (**`5.35 ms`**, `2,753` bytes).

### 4.3 E2E Protokol MCP, Streamable HTTP & Headless Sway + GTK3 (`ebecc00`)
* **`test_mcp_protocol_and_http.py`:** **PASSED**
  * `CLI doctor --json`: `OK VisualAndWindow`
  * `CLI setup snippets`: `OK` (`agy`, `codex`, `opencode`, `claude-desktop`/`cursor`)
  * `stdio MCP 2025-03-26`: 9 tools + annotations + 4 resources + silent `notifications/initialized`: `OK`
  * `Streamable HTTP`: `/healthz` (`200`), unauthenticated POST (`401`), authenticated `initialize` (`200` + `Mcp-Session-Id`), notification (`202`), `screen_observe` (`200`): `OK`
* **`e2e_headless_sway.py`:** **PASSED**
  * `action_predict` mengunggulkan `click_btn` (`confidence: 0.8245`, `predicted_state_gain: 0.1624`) vs `click_empty` (`0.3500` / `0.0888`).
  * Klik area kosong → `no_effect`, `dirty_tiles: 0`, `target_region_changed: false` (`verify_ms: 202.7`).
  * Klik tombol GTK → `state_changed`, `verify_ms: 148.5` (`54.2 ms` pada run beban ringan sebelumnya), GTK state `"button_label": "ACTIVATED #1"`, `"label": "Status: CLICKED (1)"`.
  * Ketik ke `Gtk.Entry` → `state_changed`, `verify_ms: 116.5`, `"entry_text": "hello subpixel"`.
  * Guardrails: `OutOfBounds` `(5000, 5000)` diblokir; `SIGUSR1` `KillSwitchEngaged` diblokir.
  * Recorder JSONL: **`5` `TransitionRecord`** terekam bersih.

### 4.4 Instalasi Lokal & Registrasi Agent Harness (`~/.local/bin/subpixel-mcp`)
* **`/home/dev/.local/bin/subpixel-mcp doctor` (live SwayFX `0.5.3`):** **`READY`**, **`Full`**, `wlr-screencopy(wl_shm)` + `swayipc` + `at-spi2(zbus)` + `wlr-virtual-pointer+keyboard`, `1561×877`, warmup **`98.51 ms`**, sample USSG **`4 nodes, 1,239 bytes JSON`**.
* **Antigravity CLI (`agy mcp list`):** `subpixel` — `stdio`, **`enabled`**, `/home/dev/.local/bin/subpixel-mcp`.
* **OpenAI Codex CLI (`codex mcp list`):** `subpixel` — **`enabled`**, `/home/dev/.local/bin/subpixel-mcp`.
* **OpenCode (`v2.6.3`):** konfigurasi global (`~/.config/opencode/opencode.json` / symlink `opencode.jsonc`) **sengaja tidak dimodifikasi otomatis**; `opencode mcp list` saat ini belum memiliki entri aktif. Snippet siap pakai tersedia lewat `subpixel-mcp setup --client opencode`.
