# 05 — Stack Crate Rust, Strategi Build & Roadmap Riset

Dokumen ini memetakan implementasi konkret di **Rust** beserta langkah riset dan *Proof of Concept* (PoC) bertahap untuk membuktikan setiap hipotesis arsitektur di host target (`enigma`).

---

## 1. Stack Crate Rust yang Direkomendasikan

### 1.1 MCP Server & Async Runtime
- `rmcp` (official Rust MCP SDK) — transport `stdio` & Streamable HTTP, schema macro untuk tool/resource.
- `tokio` — async runtime untuk event loop Wayland, D-Bus, PipeWire callback, dan timer verifikasi.
- `serde` / `serde_json` — serialisasi USSG dan payload MCP.

### 1.2 Layer Grafis & Zero-Copy Buffer
- `wayland-client` + `wayland-protocols` + `wayland-protocols-wlr` — klien Wayland murni untuk:
  - `zwlr_screencopy_manager_v1` / `ext-image-copy-capture-v1`
  - `zwlr_export_dmabuf_manager_v1`
  - `zwlr_foreign_toplevel_manager_v1` / `ext-foreign-toplevel-list-v1`
  - `zwlr_virtual_pointer_manager_v1` & `zwp_virtual_keyboard_manager_v1`
- `pipewire` (`pipewire-rs`) + `libspa` — opsi stream PipeWire + `xdg-desktop-portal-wlr` via `ashpd` (XDG Portal Rust wrapper).
- `drm` + `gbm` (opsional / fallback) — interaksi langsung `/dev/dri/card1` atau `/dev/dri/renderD128` jika menguji detiling atau framebuffer GPU.
- `ash` (Vulkan bindings, opsional Fase 2) — jika detiling DMA-BUF + tile hashing dipindahkan ke compute shader Intel UHD 600.
- `memmap2` + `blake3` / `xxhash-rust` — pemetaan buffer `wl_shm` / linear DMA-BUF dan hashing tile cepat.

### 1.3 Layer Struktural & Input
- `swayipc-async` (atau `swayipc`) — query tree, output, workspace, dan event subscribe window/focus dari SwayFX.
- `zbus` + `atspi` — klien D-Bus asinkron untuk pohon aksesibilitas AT-SPI2.
- `evdev` — wrapper `/dev/uinput` untuk fallback input kernel-level.
- `xkbcommon` — pembuatan keymap XKB untuk `virtual-keyboard`.

### 1.4 Layer JEPA / ML Runtime
- `ort` (ONNX Runtime bindings) — paling matang untuk menjalankan encoder/predictor ringan (INT8 / CPU / OpenVINO) dengan footprint minimal.
- `candle-core` / `burn` — alternatif pure-Rust bila ingin training eksperimental atau inference tanpa ketergantungan C++ `onnxruntime`.

---

## 2. Catatan Lingkungan Build (`enigma` & `BUILD_RULES.md`)

Mengacu pada [BUILD_RULES.md](../../../dotfiles/BUILD_RULES.md):
- Host `enigma` menganut prinsip meminimalkan pencemaran build cache berat di host dan menganjurkan kompilasi berat di dalam **Distrobox + Podman**.
- Saat pengujian awal di `enigma`:
  - Perpustakaan sistem yang dibutuhkan (`wayland-client`, `wlroots-0.19`, `libdrm`, `gbm`, `libpipewire-0.3`, `xkbcommon`, `libinput`) sudah terpasang di host (`pkg-config` terverifikasi).
  - Untuk kompilasi berkelanjutan proyek `subpixel-mcp` (yang melibatkan `cargo build` berulang + crate `pipewire`/`zbus`/`ort`), disarankan menyiapkan container Distrobox khusus (mis. `distrobox create --name subpixel-dev`) dengan `target/` cache terisolasi, lalu menjalankan binary rilisnya langsung di sesi SwayFX host.

---

## 3. Pertanyaan Riset Kritis & Roadmap Eksperimen

Sebelum menulis MCP server penuh, riset dibagi menjadi **5 fase terukur** di mana setiap fase punya hipotesis yang harus dibuktikan dengan angka benchmark nyata:

### Fase 0 — Investigasi Protokol & Hardware Baseline (Target: PoC CLI kecil)
- **Eksperimen:**
  1. Cek daftar Wayland globals yang benar-benar diekspos oleh **SwayFX 0.5.3 (`wlroots-0.19`)** di `enigma` (apakah `zwlr_export_dmabuf_manager_v1`, `zwlr_screencopy_manager_v1`, `ext_image_copy_capture_manager_v1`, `zwlr_virtual_pointer_manager_v1`, dan `zwp_virtual_keyboard_manager_v1` aktif semua).
  2. Benchmark latensi & CPU usage membaca 1 frame `1366x768` via `screencopy` (`wl_shm` linear, `copy_with_damage`) vs `export-dmabuf` + detile.
  3. Benchmark hashing grid tile `16×16` (`4.128` tile) di Celeron N4020 (target: `< 2 ms` per frame delta).

### Fase 1 — Byte-Delta & Structural Grounding Prototype
- **Eksperimen:**
  1. Gabungkan `swayipc` tree + `atspi` (`zbus`) + `ByteFrameDelta` menjadi output JSON **USSG**.
  2. Uji pada 4 aplikasi representatif di `enigma`: **Google Chrome** (DOM kompleks), **Kitty** (terminal GPU tanpa AT-SPI2 kaya), **Helix** (TUI di terminal), dan **Rofi/Waybar** (`layer-shell`).
  3. Ukur tingkat *coordinate mismatch* antara bounding box AT-SPI2, `window_rect` Sway, dan deteksi kontur byte buffer.

### Fase 2 — Deterministic Input + Closed-Loop Verification
- **Eksperimen:**
  1. Implementasikan `virtual-pointer` & `virtual-keyboard` (`wlroots`), serta fallback `/dev/uinput`.
  2. Uji loop tertutup: kirim klik ke tombol uji → tunggu event damage di region tombol → konfirmasi perubahan byte/state.
  3. Ukur *end-to-end action verification latency* (target: `< 100 ms` untuk UI responsif lokal).

### Fase 3 — MCP Server v0.1 (Baseline Tanpa ML)
- **Eksperimen:**
  1. Bungkus Fase 1 + Fase 2 ke dalam `rmcp` server (`stdio`).
  2. Uji hubungkan ke salah satu agen lokal (`opencode` / `agy`) untuk menyelesaikan tugas desktop nyata (mis. navigasi browser, isi form, kontrol terminal) menggunakan **hanya USSG + Byte Delta (0 screenshot)**.
  3. Rekam seluruh pasangan transisi `(USSG_t + byte_patches_t, action_t, USSG_{t+1} + byte_patches_{t+1})` sebagai dataset awal JEPA.

### Fase 4 — Integrasi JEPA Encoder & Predictor
- **Eksperimen:**
  1. Desain arsitektur **UI-JEPA** (Dual-Branch Encoder + Action-Conditioned Predictor).
  2. Latih pada dataset transisi Fase 3 (offload training di GPU server jika tersedia) untuk memprediksi $\hat{s}_{t+1}$ dari $(s_t, a_t)$.
  3. Evaluasi di `enigma` (via `ort` INT8 atau worker terpisah): apakah JEPA mampu mendeteksi *misclick / no-op / unexpected popup* dan memberi peringkat kandidat aksi lebih akurat dibanding heuristik statis?

---

## 4. Ringkasan Struktur Modul Kode yang Direncanakan

```text
subpixel-mcp/
├── Cargo.toml                  # Workspace / crate config (setelah masuk fase implementasi)
├── README.md
└── docs/
    ├── 01-graphics-and-buffer-layer.md
    ├── 02-hybrid-structural-grounding.md
    ├── 03-jepa-decision-architecture.md
    ├── 04-deterministic-input-and-mcp-spec.md
    └── 05-rust-crate-stack-and-research-roadmap.md
```

*(Struktur crate `src/` seperti `capture/`, `grounding/`, `jepa/`, `input/`, `mcp/` akan dibuat setelah hasil riset Fase 0 mengonfirmasi protokol compositor dan jalur linearisasi byte paling optimal.)*
