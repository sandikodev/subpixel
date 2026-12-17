---
title: "05 — Workspace Rust & Roadmap Riset"
description: "Struktur Cargo Workspace (subpixel-core, subpixel-mcp, backends), crate pilihan, dan Fase 0–4."
section: "architecture"
order: 5
badge: "Rust Stack"
---

Dokumen ini memetakan implementasi konkret di **Rust** beserta desain **Cargo Workspace lintas platform** (Linux, Windows, macOS, dan **Redox OS**) dan langkah *Proof of Concept* (PoC) bertahap.

---

## 1. Desain Cargo Workspace & Stack Crate Rust

Agar inti proyek tidak terkunci pada satu OS atau C library, repositori dipisahkan menjadi workspace crate yang tegas:

- **`subpixel-core`** *(100% Pure Rust, nol C FFI, independen dari MCP & kompatibel Linux/Windows/macOS/**Redox OS**)*:
  - Definisi 4 trait PAL (`FrameSource`, `WindowTreeSource`, `SemanticTreeSource`, `InputSink`), tipe `LinearFrameSlice`, `ByteFrameDelta`, USSG, segmentasi edge/kontras, `blake3`/`xxhash-rust`, dan antarmuka JEPA.
- **`subpixel-mcp`** *(Adapter Harness MCP — Lintas OS)*:
  - `rmcp` (official Rust MCP SDK: `stdio` & *Streamable HTTP*), `tokio`, `serde`/`serde_json`, *runtime capability probe*, guardrails, dan audit logger. *(Dipisahkan dari core agar nantinya mudah didampingi adapter lain seperti `subpixel-cli`, `subpixel-daemon` gRPC/Unix socket, atau FFI/SDK bahasa lain — lihat [Dokumen 10](/subpixel/docs/10-industry-landscape-domain-workflows-and-mcp-decoupling/).)*
- **`subpixel-backend-unix`** *(Shared `#[cfg(unix)]` selain macOS/Redox: mencakup Linux + FreeBSD + OpenBSD + NetBSD untuk Wayland/PipeWire/X11/D-Bus, dengan `#[cfg(target_os = "linux")]` khusus ioctl kernel seperti `/dev/uinput` & `DRM`)*
- **`subpixel-backend-windows`** *(`windows-rs`: `DXGI Desktop Duplication` + `IUIAutomation` + Win32 `SendInput`)*
- **`subpixel-backend-macos`** *(`ScreenCaptureKit` + `AXUIElement` + `CGEventPost`)*
- **`subpixel-backend-redox`** *(Native Rust Redox schemes: `display:` / `orbital:` / `inputd`)*

### 1.1 MCP Server & Async Runtime
- `rmcp` (official Rust MCP SDK) — transport `stdio` & Streamable HTTP, schema macro untuk tool/resource.
- `tokio` — async runtime untuk event loop compositor, D-Bus, PipeWire callback, dan timer verifikasi.
- `serde` / `serde_json` — serialisasi USSG dan payload MCP.

### 1.2 Backend Grafis & Zero-Copy Buffer (Per Platform)
- **Unix (`subpixel-backend-unix` — Linux, FreeBSD, OpenBSD, NetBSD):**
  - `wayland-client` + `wayland-protocols` + `wayland-protocols-wlr` (`zwlr_screencopy_manager_v1`, `ext-image-copy-capture-v1`, `zwlr_export_dmabuf_manager_v1`, `ext-foreign-toplevel-list-v1`, `zwlr_virtual_pointer_manager_v1`, `zwp_virtual_keyboard_manager_v1`).
  - `pipewire` (`pipewire-rs`) + `ashpd` (portal fallback terverifikasi untuk GNOME/KDE).
  - `reis` (implementasi pure-Rust untuk protokol **`libei`/`libeis`**) + `ashpd` (`RemoteDesktop::ConnectToEIS`).
  - `x11rb` (fallback X11 `MIT-SHM`/`XDamage`/`RANDR`/`EWMH`/`XTest`).
  - `drm` + `gbm` / `ash` (khusus Linux / opsi GPU detiling).
- **Windows (`subpixel-backend-windows`):** `windows` (`windows-rs`) untuk `DXGI` (`IDXGIOutputDuplication`), `Win32::Graphics::Dwm`, dan `IUIAutomation`.
- **macOS (`subpixel-backend-macos`):** `screencapturekit` / `core-graphics` / `accessibility-sys`.
- **Redox OS (`subpixel-backend-redox`):** Akses *scheme* langsung (`redox_syscall` / `std::fs::File` ke `display:`/`orbital:` & `inputd`) tanpa C FFI.
- **Core Hashing & Memory (`subpixel-core`):** `memmap2` (target POSIX/Windows), `blake3` / `xxhash-rust`.

### 1.3 Layer Struktural & Input (Linux Backend)
- `swayipc-async` (opsional untuk Sway) & protokol standar `ext-foreign-toplevel-list-v1`.
- `zbus` + `atspi` — klien D-Bus asinkron untuk pohon aksesibilitas AT-SPI2.
- `evdev` + `xkbcommon` — input fallback `/dev/uinput` & keymap XKB.

### 1.4 Layer JEPA / ML Runtime
- `ort` (ONNX Runtime bindings) — paling matang untuk menjalankan encoder/predictor ringan (INT8 / CPU / GPU) di Linux/Windows/macOS.
- `candle-core` / `burn` — alternatif **pure Rust** tanpa dependensi C++, sangat penting untuk portabilitas penuh termasuk target **Redox OS** dan edge device.

---

## 2. Catatan Lingkungan Build (`enigma` & `BUILD_RULES.md`)

Mengacu pada [BUILD_RULES.md](https://github.com/sandikodev/subpixel):
- Host `enigma` menganut prinsip meminimalkan pencemaran build cache berat di host dan menganjurkan kompilasi berat di dalam **Distrobox + Podman**.
- Saat pengujian awal di `enigma`:
  - Perpustakaan sistem yang dibutuhkan (`wayland-client`, `wlroots-0.19`, `libdrm`, `gbm`, `libpipewire-0.3`, `xkbcommon`, `libinput`) sudah terpasang di host (`pkg-config` terverifikasi).
  - Untuk kompilasi berkelanjutan proyek `subpixel` (yang melibatkan `cargo build` berulang + crate `pipewire`/`zbus`/`ort`), disarankan menyiapkan container Distrobox khusus (mis. `distrobox create --name subpixel-dev`) dengan `target/` cache terisolasi, lalu menjalankan binary rilisnya langsung di sesi SwayFX host.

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

### Fase 3 — MCP Server v0.1 & Portabilitas PAL (Baseline Tanpa ML)
- **Eksperimen:**
  1. Bungkus Fase 1 + Fase 2 ke dalam `rmcp` server (`stdio` + opsi `Streamable HTTP`) dengan **PAL traits** terisolasi di `subpixel-core`.
  2. Validasi *runtime auto-probe* dan *graceful degradation* (uji mematikan `AT-SPI2` atau memakai WM tanpa `swayipc`) serta uji hubungkan ke agen lokal (`opencode` / `agy`) untuk tugas desktop nyata (0 screenshot).
  3. Rekam pasangan transisi `(USSG_t + byte_patches_t, action_t, USSG_{t+1} + byte_patches_{t+1})` sebagai dataset awal JEPA.

### Fase 4 — Integrasi JEPA & Ekspansi Backend Komunitas (Windows / macOS / PipeWire / Redox OS)
- **Eksperimen:**
  1. Desain & latih **UI-JEPA** (Dual-Branch Encoder + Action-Conditioned Predictor) dari dataset transisi Fase 3; evaluasi via `ort` INT8 atau `candle` pure-Rust.
  2. Uji kompilasi lintas-target `subpixel-core` ke `x86_64-pc-windows-msvc`, `aarch64-apple-darwin`, dan `x86_64-unknown-redox`.
  3. Implementasikan backend komunitas: `PipeWire + X11` (Linux universal), `DXGI + UIAutomation + SendInput` (Windows), `ScreenCaptureKit + AXUIElement` (macOS), serta PoC scheme **`display:` / `orbital:` / `inputd`** di **Redox OS**.

---

## 4. Ringkasan Struktur Workspace yang Direncanakan

```text
subpixel/
├── Cargo.toml                            # Cargo Workspace root
├── README.md
├── crates/
│   ├── subpixel-core/                    # Pure Rust: PAL traits, byte-delta, USSG, JEPA iface
│   ├── subpixel/                     # MCP server (rmcp), runtime probe, guardrails
│   ├── subpixel-backend-unix/            # Shared Unix (Linux/BSD): Wayland, PipeWire, X11, libei/reis, AT-SPI2
│   ├── subpixel-backend-windows/         # DXGI Desktop Duplication + IUIAutomation + SendInput
│   ├── subpixel-backend-macos/           # ScreenCaptureKit + AXUIElement + CGEventPost
│   └── subpixel-backend-redox/           # Native Redox OS schemes (Orbital / display: / inputd)
└── docs/
    ├── 01-graphics-and-buffer-layer.md
    ├── 02-hybrid-structural-grounding.md
    ├── 03-jepa-decision-architecture.md
    ├── 04-deterministic-input-and-mcp-spec.md
    ├── 05-rust-crate-stack-and-research-roadmap.md
    ├── 06-use-cases-and-community-primer.md
    ├── 07-transport-deployment-and-security.md
    ├── 08-cross-platform-hal-and-redox.md
    ├── 09-os-display-taxonomy-and-capability-matrix.md
    └── 10-industry-landscape-domain-workflows-and-mcp-decoupling.md
```

*(Workspace `crates/` akan diinisialisasi setelah hasil riset Fase 0 memvalidasi kontrak trait `FrameSource` dan `InputSink` di host baseline.)*
