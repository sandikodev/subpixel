---
title: "Arsip Progres, Artifak & Audit Evaluasi PoC"
description: "Catatan jujur kronologi pengerjaan, persentase capaian nyata vs visi docs/01–10, inventaris artifak kode, dan hasil evaluasi terukur Gate 0–3."
section: "openkb"
order: 13
badge: "Audit Log"
---

Dokumen ini adalah **arsip audit jujur** dari progres implementasi **`subpixel`**—mencatat **kapan** tiap bagian dikerjakan, **sejauh mana** progres aktual dibanding visi penuh di `docs/01`–`10`, **artifak kode** apa saja yang benar-benar ada di repositori, serta **hasil evaluasi terukur** beserta batasannya.

---

## 1. Penilaian Progres Jujur (Per 18 Desember 2026)

| Perspektif Pengukuran | Estimasi Tuntas | Keterangan Faktual |
|---|---:|---|
| **PoC Single-Host (`Gate 0 – Gate 3`)** | **~85% – 90%** | Persepsi byte-buffer nyata, USSG, injeksi input Wayland, guardrail, MCP server (`stdio` + loopback HTTP), dan transition recorder sudah berjalan end-to-end. Sisa ~10–15% ada pada uji tugas panjang lintas-window via agen LLM sungguhan dan pengumpulan ratusan transisi dataset nyata. |
| **Keseluruhan Visi (`docs/01`–`10`)** | **~25% – 30%** | Bagian core pure-Rust dan driver awal `wlroots`/`SwayFX` sudah terbukti bekerja (`< 2 ms` tile hash, `< 100 ms` verifikasi). Sisa ~70–75% adalah backend OS lain (`PipeWire/libei`, `X11`, `Windows`, `macOS`, `Redox OS`), training neural `UI-JEPA`, keamanan transport remote (`Bearer`/TLS), dan adapter non-MCP (`CLI`/`Daemon`/`SDK`). |

### Breakdown Per Lapisan

| Area di `docs/` | Progres | Status Implementasi Nyata | Yang Belum Dikerjakan |
|---|---:|---|---|
| **Riset, PAL & Core Engine** (`docs/01`, `02`, `05`, `subpixel-core`) | **~75%** | 10 dokumen spec + 4 trait PAL pure Rust; tile hash `16×16`; segmentasi kontras; USSG + occlusion + graceful degradation; guardrails. | Zero-copy GPU `DMA-BUF` + detile (`01`), `ext-image-copy-capture-v1` / `ext-foreign-toplevel-list-v1` aktif, multi-monitor lanjut. |
| **MCP Server & Transport** (`docs/04`, `07`, `subpixel-mcp`) | **~65%** | 8 tools + 4 resources; `stdio` & loopback `Streamable HTTP`; `SIGUSR1` kill-switch; JSONL recorder. | Auth `Bearer`/mTLS remote, redaksi PII & audit logger persisten (`07`), notifikasi streaming reaktif. |
| **Backend Unix** (`docs/05`, `08`, `09`, `subpixel-backend-unix`) | **~25%** | Jalur Wayland `wlroots` (`wlr-screencopy` + `swayipc` + `AT-SPI2` + `wlr-virtual-pointer`/`keyboard`). | `PipeWire` + `ashpd` Portal & `libei`/`reis` (GNOME/KDE), `X11` (`x11rb`), `/dev/uinput`, matriks FreeBSD/OpenBSD/NetBSD. |
| **UI-JEPA Decision Engine** (`docs/03`) | **~15%** | Skema `TransitionRecord`, encoder laten 32-dimensi deterministik, scoring target & evaluator `state_changed` vs `no_effect`. | Pengumpulan ratusan/ribuan transisi nyata, training Dual-Branch Encoder + Action-Conditioned Predictor, inferensi neural `ort`/`candle`/`burn`. |
| **OS Lain & Adapter Non-MCP** (`docs/05`, `08`, `10`) | **0% kode** | Arsitektur trait & taksonomi sudah dipetakan di dokumentasi. | Implementasi `subpixel-backend-windows` (`DXGI`), `subpixel-backend-macos` (`ScreenCaptureKit`), `subpixel-backend-redox` (`Orbital`), serta `subpixel-cli` / `subpixel-daemon` / SDK. |

---

## 2. Kronologi Pengerjaan (Berdasarkan Riwayat Git)

Seluruh pekerjaan pada tahap awal dan PoC tercatat secara kronologis pada **18 Desember 2026 (`+0700` / WIB)** lintas tiga cabang (`main`, `openkb/sandikodev`, dan `gh-pages`):

### Gelombang 1 — Riset Arsitektur, Taksonomi Lintas OS & Sosialisasi (`00:19 – 01:29 WIB`)
* [`3bfbe49`](https://github.com/sandikodev/subpixel/commit/3bfbe49) (`00:19:37`) — Inisiasi riset awal (`docs/01`–`06`), primer komunitas, maskot visual (`assets/`), dan template GitHub.
* [`c8c05f3`](https://github.com/sandikodev/subpixel/commit/c8c05f3) (`00:29:47`) — Dekoupling dokumen transport dari gateway eksternal agar fokus pada `subpixel-mcp` mandiri (`docs/07`).
* [`f3d1c90`](https://github.com/sandikodev/subpixel/commit/f3d1c90) (`00:46:25`) — Desain **Platform Abstraction Layer (PAL)** lintas platform, *zero-config auto-probe*, *graceful degradation*, dan kompatibilitas **Redox OS** (`docs/08`).
* [`65186e6`](https://github.com/sandikodev/subpixel/commit/65186e6) (`01:17:35`) — Pemetaan **taksonomi 7 lapis OS/Display** (Linux/BSD DE/WM, Windows, macOS, Redox OS) beserta capability matrix (`docs/09`).
* [`9dad5a3`](https://github.com/sandikodev/subpixel/commit/9dad5a3) (`01:29:30`) — Kajian lanskap *computer use* industri, studi alur kerja marketing/marketplace, dan pemisahan engine inti dari socket MCP (`docs/10`).

### Gelombang 2 — Konvensi OpenKB, Closed-Loop Harness & Portal Publik (`01:49 – 03:18 WIB`)
* [`8409dd0`](https://github.com/sandikodev/subpixel/commit/8409dd0) (`01:49:20`) — Penetapan `.openkb/SHARED/` (*evaluation gates* Gate 0–4 & blueprint closed-loop agentic) dan konvensi orphan branch `openkb/<username>`.
* [`6fb02a3`](https://github.com/sandikodev/subpixel/commit/6fb02a3) (`01:50:27`, branch `openkb/sandikodev`) — Inisialisasi `evaluation-tracker.md` dan alur kerja personal.
* [`9f9620b`](https://github.com/sandikodev/subpixel/commit/9f9620b) (`01:57:13`) → [`cfa83bc`](https://github.com/sandikodev/subpixel/commit/cfa83bc) (`02:04:28`) → [`ac68020`](https://github.com/sandikodev/subpixel/commit/ac68020) (`02:07:34`) — Penamaan proyek menjadi **`subpixel`** dan pemindahan script harness agen personal ke orphan branch `openkb/sandikodev`.
* [`c1585e9`](https://github.com/sandikodev/subpixel/commit/c1585e9) (`02:42:34`, branch `gh-pages`) → [`dc01afc`](https://github.com/sandikodev/subpixel/commit/dc01afc) (`02:51:56`) — Peluncuran situs landing & portal dokumentasi Astro 7.5 + Tailwind 4.3.
* [`044e783`](https://github.com/sandikodev/subpixel/commit/044e783) (`03:18:50`, branch `openkb/sandikodev`) — Isolasi worktree agen di `.openkb/PERSONAL/worktrees/`.

### Gelombang 3 — Implementasi Rust Workspace, Optimasi & Verifikasi Gate 0–3 (`03:20 – 16:52 WIB`)
* [`13bddc8`](https://github.com/sandikodev/subpixel/commit/13bddc8) (`16:52:01`, branch `openkb/sandikodev`) — Pencatatan metrik aktual Gate 0–3 ke `evaluation-tracker.md`.
* [`e00ac21`](https://github.com/sandikodev/subpixel/commit/e00ac21) (`16:52:05`, branch `main`) — Commit implementasi penuh **26 file (`+5,834` baris)**: `subpixel-core`, `subpixel-backend-unix`, `subpixel-mcp`, serta test E2E `e2e_headless_sway.py`.

---

## 3. Inventaris Artifak Kode (`main` @ [`e00ac21`](https://github.com/sandikodev/subpixel/tree/e00ac21))

### Workspace & `subpixel-core` (100% Pure Rust, nol C FFI)

| File | Baris | Peran & Simbol Utama |
|---|---:|---|
| [`Cargo.toml`](https://github.com/sandikodev/subpixel/blob/e00ac21/Cargo.toml) | 13 | Workspace root (edition `2024`, `v0.1.0`, MIT) untuk 3 crate |
| [`crates/subpixel-core/src/frame.rs`](https://github.com/sandikodev/subpixel/blob/e00ac21/crates/subpixel-core/src/frame.rs) | 128 | `PixelFormat` (`Bgra8`, `Bgrx8`, `Rgba8`, `Rgbx8`), `Rect`, `LinearFrameSlice`, `OwnedLinearFrame` |
| [`crates/subpixel-core/src/delta.rs`](https://github.com/sandikodev/subpixel/blob/e00ac21/crates/subpixel-core/src/delta.rs) | 362 | `TileHasher` (row-major 64-byte band mixer, `16×16`), `compute_frame_stats`, `DirtyTile`, `ByteFrameDelta` |
| [`crates/subpixel-core/src/pal.rs`](https://github.com/sandikodev/subpixel/blob/e00ac21/crates/subpixel-core/src/pal.rs) | 111 | 4 PAL traits (`FrameSource`, `InputSink`, `WindowTreeSource`, `SemanticTreeSource`), `CapabilityManifest` |
| [`crates/subpixel-core/src/segment.rs`](https://github.com/sandikodev/subpixel/blob/e00ac21/crates/subpixel-core/src/segment.rs) | 326 | `extract_visual_boxes`, `inspect_patch`, `region_edge_score`, `PatchInspection` |
| [`crates/subpixel-core/src/ussg.rs`](https://github.com/sandikodev/subpixel/blob/e00ac21/crates/subpixel-core/src/ussg.rs) | 326 | `build_ussg`, `diff_ussg`, `find_occluding_surface`, `ScreenSceneGraph`, `UssgNode` |
| [`crates/subpixel-core/src/guardrails.rs`](https://github.com/sandikodev/subpixel/blob/e00ac21/crates/subpixel-core/src/guardrails.rs) | 226 | `GuardrailEngine`, `GuardrailConfig` (proteksi `swaylock`/`pinentry`/`KeePassXC`/`1password`/`bitwarden`, `20` aksi/detik) |
| [`crates/subpixel-core/src/jepa.rs`](https://github.com/sandikodev/subpixel/blob/e00ac21/crates/subpixel-core/src/jepa.rs) | 349 | `LATENT_DIM = 32`, `encode_latent_state`, `predict_next_latent`, `score_candidate_actions`, `evaluate_transition`, `TransitionRecord` |

### `subpixel-backend-unix` (Wayland `wlroots` + SwayIPC + AT-SPI2)

| File | Baris | Peran & Simbol Utama |
|---|---:|---|
| [`crates/subpixel-backend-unix/src/wayland_probe.rs`](https://github.com/sandikodev/subpixel/blob/e00ac21/crates/subpixel-backend-unix/src/wayland_probe.rs) | 643 | `probe_wayland_globals`, `capture_wl_shm_frame` (`Argb8888`/`Xrgb8888`/`Abgr8888`/`Xbgr8888`), `WaylandScreencopyFrameSource`, `run_gate0_probe` |
| [`crates/subpixel-backend-unix/src/sway_tree.rs`](https://github.com/sandikodev/subpixel/blob/e00ac21/crates/subpixel-backend-unix/src/sway_tree.rs) | 177 | `SwayIpcWindowTree` (`WindowTreeSource` + fractional scale & output bounds) |
| [`crates/subpixel-backend-unix/src/atspi_tree.rs`](https://github.com/sandikodev/subpixel/blob/e00ac21/crates/subpixel-backend-unix/src/atspi_tree.rs) | 197 | `AtSpiSemanticSource` via `zbus 6.7` (app hint, pruning `!showing`, budget `18 ms`) |
| [`crates/subpixel-backend-unix/src/wayland_input.rs`](https://github.com/sandikodev/subpixel/blob/e00ac21/crates/subpixel-backend-unix/src/wayland_input.rs) | 474 | `WaylandVirtualInputSink` (`zwlr_virtual_pointer_manager_v1` + `zwp_virtual_keyboard_manager_v1` + keymap US embedded) |
| [`crates/subpixel-backend-unix/src/probe.rs`](https://github.com/sandikodev/subpixel/blob/e00ac21/crates/subpixel-backend-unix/src/probe.rs) | 180 | `probe_unix_platform()` zero-config discovery & env override `SUBPIXEL_WINDOW_BACKEND` / `SUBPIXEL_SEMANTIC_BACKEND` |
| `bin/gate0_probe.rs` & `bin/gate1_ussg.rs` | 117 | CLI benchmark & probe Gate 0 dan Gate 1 |

### `subpixel-mcp` & Pengujian E2E

| File | Baris | Peran & Simbol Utama |
|---|---:|---|
| [`crates/subpixel-mcp/src/engine.rs`](https://github.com/sandikodev/subpixel/blob/e00ac21/crates/subpixel-mcp/src/engine.rs) | 685 | `SubpixelEngine` (orkestrasi observe → predict → guardrail → input → verify byte delta → record JSONL) |
| [`crates/subpixel-mcp/src/mcp.rs`](https://github.com/sandikodev/subpixel/blob/e00ac21/crates/subpixel-mcp/src/mcp.rs) | 252 | Definisi & dispatch JSON-RPC 2.0 (8 tools + 4 resources) |
| [`crates/subpixel-mcp/src/main.rs`](https://github.com/sandikodev/subpixel/blob/e00ac21/crates/subpixel-mcp/src/main.rs) | 195 | Runtime `stdio`, loopback `--transport streamable-http`, handler `SIGUSR1`, `--record-transitions` |
| [`crates/subpixel-mcp/tests/e2e_headless_sway.py`](https://github.com/sandikodev/subpixel/blob/e00ac21/crates/subpixel-mcp/tests/e2e_headless_sway.py) | 303 | Uji E2E otomatis dalam `WLR_BACKENDS=headless sway` + aplikasi GTK3 nyata |

---

## 4. Hasil Evaluasi & Pengukuran Nyata

Lingkungan uji baseline: **`enigma`** — Arch Linux (`7.2.9-zen1-1-zen`), **SwayFX `0.5.3`** (`wlroots-0.19`), Intel Celeron N4020 (2C/2T), UHD Graphics 600, resolusi `1366×768`.

### 4.1 Unit Tests (`cargo test --workspace`)
* **`8 passed; 0 failed`** di `subpixel-core` (0 test unit di `subpixel-backend-unix` & `subpixel-mcp` karena pengujian keduanya berjalan live di level integrasi/E2E):
  * `grid_count_matches_1366x768_baseline`, `detects_exact_dirty_tile_on_single_pixel_change`, `frame_stats_calculates_expected_luma`
  * `blocks_protected_out_of_bounds_occluded_and_kill_switch`, `jepa_scores_grounded_action_and_detects_no_effect`
  * `graceful_degradation_when_window_and_semantic_sources_absent`, `overlay_marks_underlying_semantic_node_occluded`, `extracts_synthetic_button_box_from_raw_bytes`

### 4.2 Gate 0 & Gate 1 (Live di Host SwayFX `0.5.3` / `wayland-1`)
* **Wayland Registry (`gate0-probe`):** terdeteksi **`53` globals**, termasuk `ext_image_copy_capture_manager_v1 (v1)`, `zwlr_screencopy_manager_v1 (v3)`, `zwlr_export_dmabuf_manager_v1 (v1)`, `ext_foreign_toplevel_list_v1 (v1)`, `zwlr_virtual_pointer_manager_v1 (v2)`, `zwp_virtual_keyboard_manager_v1 (v1)`.
* **Tile Hashing (`16×16` = `4,128` tile, 100 iterasi):**
  * Sebelum optimasi cache-locality (scan per-tile vertikal `Xxh3`): median **`7.224 ms`**.
  * Setelah optimasi row-major 64-byte word mixer (`update_tile_row_64`): median **`1.045 ms`** (`min 0.980 ms`, `p95 1.145 ms`, `max 1.378 ms` — lulus target `< 2.0 ms`).
* **Hybrid USSG (`gate1-ussg`):**
  * Mode `Full`: **`11.10 ms`** (`delta 1.30 ms` + `segment 3.48 ms` + `window 1.11 ms` + `semantic 5.21 ms` setelah pruning `!showing` AT-SPI2 dari awalnya `67.59 ms`), payload **`3,202` bytes**, `14` nodes.
  * Mode terdegradasi: `VisualAndWindow` (**`6.60 ms`**, `2,777` bytes) & `MinimalByteOnly` (**`5.35 ms`**, `2,753` bytes).

### 4.3 Gate 2 & Gate 3 (Live E2E Headless Sway + GTK3 + Loopback HTTP)
* **Headless Sway + GTK3 (`e2e_headless_sway.py` via `stdio`):**
  * Capabilities: `VisualAndWindow` (`wlr-screencopy(wl_shm)` + `wlr-virtual-pointer+keyboard` + `swayipc`).
  * `action_predict` JEPA memeringkat `click_btn` (`confidence: 0.8245`, `predicted_state_gain: 0.1624`) di atas `click_empty` (`0.3500` / `0.0888`).
  * Klik area kosong → `no_effect`, `dirty_tiles: 0`, `target_region_changed: false` (`184.5 ms` pada verifikasi ulang terbaru).
  * Klik tombol GTK → `state_changed` (`54.2 ms` awal / `75.8 ms` verifikasi ulang), state GTK terkonfirmasi berubah (`"button_label": "ACTIVATED #1"`, `"label": "Status: CLICKED (1)"`).
  * Ketik ke `Gtk.Entry` → `state_changed` (`103.3–119.8 ms`), `"entry_text": "hello subpixel"`.
  * Guardrails: `OutOfBounds` `(5000, 5000)` diblokir; setelah sinyal `SIGUSR1`, `KillSwitchEngaged` memblokir input berikutnya.
  * Recorder JSONL: **`5` `TransitionRecord`** terekam bersih.
* **Streamable HTTP Loopback (`127.0.0.1:18787`):** `initialize` (`subpixel-mcp 0.1.0`) dan `screen_observe` (`Full`, `8` nodes) berhasil merespons live.

---

## 5. Catatan Temuan Teknis Penting Selama PoC

1. **Negotiation Format SwayFX:** SwayFX `0.5.3` memilih `ShmFormat::Xbgr8888` (`PixelFormat::Rgbx8`) pada host uji, sehingga parser frame harus menangani keempat varian `Argb8888`, `Xrgb8888`, `Abgr8888`, `Xbgr8888` beserta flag Y-invert.
2. **Cache-Line Hashing di CPU Daya Rendah:** Iterasi tile kolom-demi-kolom menyebabkan cache miss berat pada Celeron N4020; membaca buffer secara sekuensial per baris (`update_tile_row_64`) memangkas latensi ~7× lipat menjadi `1.045 ms`.
3. **Normalisasi Vektor Laten JEPA:** Penambahan skor tanpa batas per dirty tile sempat membuat `385` tile redraw latar mendominasi vektor laten (`L2^2 = 1.70`); normalisasi `strip_x`/`strip_y` (`/ 128.0`, clamped `[0, 1]`) memulihkan keseimbangan skor prediksi.
