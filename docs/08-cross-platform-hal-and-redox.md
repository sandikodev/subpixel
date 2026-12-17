# 08 — Cross-Platform PAL, Zero-Config Discovery & Dukungan Redox OS

Mengikat `subpixel-mcp` secara langsung ke satu stack desktop (misalnya hanya `swayipc` + `wlroots` + `AT-SPI2`) akan menjadikannya proyek mainan yang langsung gagal atau crash ketika dijalankan di GNOME, KDE, X11, Windows, macOS, maupun **Redox OS**.

Di sisi lain, meminta pengguna atau kontributor menulis konfigurasi deklaratif manual untuk mendefinisikan stack OS/DE/WM mereka adalah pola yang rapuh. Karena itu `subpixel-mcp` dirancang sejak awal dengan **Platform Abstraction Layer (PAL)** yang tipis, **Runtime Capability Auto-Probe**, dan **Graceful Degradation**.

---

## 1. Pemisahan Inti OS-Agnostic vs Adapter Platform

Kabar baiknya: **~80% arsitektur `subpixel-mcp` bersifat 100% independen terhadap OS maupun compositor** (*pure Rust*, nol dependensi C/OS):

```text
┌─────────────────────────────────────────────────────────────────────────┐
│  CORE & PROTOKOL (100% Pure Rust, Lintas OS — Tanpa C FFI Wajib)        │
│  • Tile Hashing & Dirty-Rect Delta (pada LinearFrameSlice BGRA8/RGBA8)  │
│  • Segmentasi Kontras/Edge/Box langsung dari byte mentah                │
│  • Coordinate Reconciliation & Unified Screen Scene Graph (USSG)        │
│  • JEPA State Encoder / Predictor (Interface Tensor / Latent)           │
│  • MCP Server (rmcp) & Guardrails (Bounds, Rate-Limit, Audit Log)       │
└───────────────────────────────────┬─────────────────────────────────────┘
                                    │ 4 Trait Kontrak PAL (subpixel-core)
          ┌─────────────────────────┼─────────────────────────┬────────────────────┐
          ▼                         ▼                         ▼                    ▼
┌───────────────────┐    ┌────────────────────┐    ┌────────────────────┐  ┌──────────────────┐
│  Backend Linux    │    │  Backend Windows   │    │   Backend macOS    │  │ Backend Redox OS │
│  Wayland/PipeWire │    │  DXGI + UIA +      │    │  ScreenCaptureKit  │  │ Orbital + Schemes│
│  + X11 + AT-SPI2  │    │  Win32 + SendInput │    │  + AXUI + CGEvent  │  │ (100% Native Rust│
└───────────────────┘    └────────────────────┘    └────────────────────┘  └──────────────────┘
```

### Empat Trait PAL di `subpixel-core`

| Trait PAL | Sifat | Tugas Minimal |
|---|---|---|
| `FrameSource` | **Wajib** | Menghasilkan stream/snapshot byte linear (`BGRA8`/`RGBA8`) beserta `damage_rects` (jika tersedia dari driver/compositor). |
| `InputSink` | **Wajib** | Mengeksekusi koordinat absolut/relatif pointer & keyboard secara deterministik sesuai ruang koordinat output. |
| `WindowTreeSource` | **Opsional (*Best-Effort*)** | Mengembalikan daftar window, `rect`, `z-order`/focus, `app_id`/PID, dan overlay. Jika tidak tersedia, core memodelkan seluruh layar sebagai 1 root surface. |
| `SemanticTreeSource` | **Opsional (*Best-Effort*)** | Mengembalikan pohon widget aksesibilitas (role, label, extents, state). Jika tidak tersedia, USSG otomatis ditopang 100% oleh segmentasi byte + JEPA. |

---

## 2. Matriks Implementasi Lintas OS & Display Stack

| Trait | Linux: Wayland (`wlroots`) | Linux: Wayland (GNOME/KDE/Umum) | Linux: X11 | Windows (10/11) | macOS | **Redox OS** |
|---|---|---|---|---|---|---|
| **`FrameSource`** | `ext-image-copy-capture-v1` / `wlr-screencopy` / `export-dmabuf` | `PipeWire` + `xdg-desktop-portal` (`SPA_META_VideoDamage`) | `XShmGetImage` + `XDamage` | **DXGI Desktop Duplication** (`IDXGIOutputDuplication` + `GetFrameDirtyRects`) / WGC | **ScreenCaptureKit** (`SCStream` → `IOSurface`) | Scheme **`display:` / `orbital:`** & framebuffer driver (`vesad`, `virtio-gpud`) |
| **`WindowTreeSource`** | `ext-foreign-toplevel-list` / IPC (`swayipc`, Hyprland) | Portal / D-Bus compositor (jika tersedia) | `EWMH` (`_NET_CLIENT_LIST_STACKING`) | Win32 `EnumWindows` + `DwmGetWindowAttribute` | `CGWindowListCopyWindowInfo` | Handle window / metadata **Orbital** (`orbital:` scheme) |
| **`SemanticTreeSource`** | `AT-SPI2` (`zbus`) | `AT-SPI2` (`zbus`) | `AT-SPI2` (`zbus`) | **UI Automation** (`IUIAutomation` COM) | **`AXUIElement`** Accessibility API | Kosong (*Graceful Fallback* ke Byte+JEPA, atau scheme inspeksi opsional) |
| **`InputSink`** | `wlr-virtual-pointer` & `virtual-keyboard` | `libei` / `RemoteDesktop` Portal / `/dev/uinput` | `XTest` | Win32 **`SendInput`** | **`CGEventPost`** | Daemon **`inputd`** / event injection ke **Orbital** scheme |

> **Fakta Penting:** Windows (`DXGI Desktop Duplication` + `IUIAutomation`) dan macOS (`ScreenCaptureKit` + `AXUIElement`) justru memiliki API yang jauh lebih seragam dibanding fragmentasi compositor Linux—sementara **Redox OS** memiliki keselarasan bahasa 100% di Rust.

---

## 3. Zero-Config Runtime Probe & *Graceful Degradation*

Pengguna **tidak pernah** menulis file konfigurasi manual untuk memberi tahu DE/WM atau OS apa yang mereka pakai.

### 3.1 Alur Deteksi Otomatis Saat Startup (`probe_platform()`)
1. **Compile-time target selection** (`#[cfg(target_os = "...")]`) memilih keluarga adapter OS yang relevan.
2. **Runtime capability probing** (contoh pada Linux):
   - Cek sesi Wayland (`WAYLAND_DISPLAY`): probe Wayland registry globals → prioritaskan `ext-image-copy-capture-v1` / `zwlr_screencopy_manager_v1` + `virtual-pointer`.
   - Jika compositor tidak mengekspos protokol `wlroots` (misalnya GNOME Mutter atau KDE KWin): otomatis jatuh ke **PipeWire ScreenCast + RemoteDesktop/libei**.
   - Jika bukan sesi Wayland (`DISPLAY` X11 aktif): otomatis jatuh ke **X11 (`XShm` + `XDamage` + `EWMH` + `XTest`)**.
   - Jalankan `SemanticTreeSource` dan `WindowTreeSource` dalam mode *non-fatal probe*: jika D-Bus `AT-SPI2` mati atau IPC WM tidak ada, backend tetap menyala dengan status `CapabilityLevel::Degraded` (bukan panic/crash!).

### 3.2 Matriks Degradasi Halus (*Graceful Degradation*)

| Kondisi Lingkungan | Apa yang Tetap Jalan | Bagaimana USSG & JEPA Menyesuaikan |
|---|---|---|
| **Lengkap** (Frame + WindowTree + SemanticTree) | Semua cabang aktif | Fusi penuh: koordinat eksak + label semantik + verifikasi byte-delta. |
| **Tanpa `SemanticTreeSource`** (mis. `kitty`, game, `<canvas>`, WM minimalis, atau **Redox OS**) | `FrameSource` + `WindowTreeSource` + `InputSink` | Node UI diekstrak dari `ByteFrameDelta` (edge/box segmentation) + patch encoder JEPA. |
| **Tanpa `WindowTreeSource` & `SemanticTreeSource`** (mode minimalis universal) | `FrameSource` + `InputSink` | Layar dimodelkan sebagai 1 root surface `(0, 0, W, H)`. Semua interaksi mengandalkan tile delta, segmentasi kontras, dan model dunia JEPA. |

Inilah alasan mendasar mengapa cabang **Byte-First + JEPA** tidak bisa digantikan oleh wrapper `AT-SPI2`/`UIA` semata: ia menjamin proyek ini **tidak pernah lumpuh** di lingkungan yang tidak standar.

---

## 4. Studi Mendalam: Penerapan di **Redox OS** (Native Rust)

**Redox OS** adalah sistem operasi mikrokernel yang ditulis sepenuhnya dalam **Rust** (mulai dari kernel, driver userspace, display server **Orbital**, hingga toolkit GUI). Hal ini memberi keselarasan arsitektural yang sangat tinggi dengan `subpixel-mcp`:

### 4.1 Arsitektur Grafis & Input Redox OS
Berbeda dari Linux yang memisahkan DRM/Wayland/D-Bus/evdev dengan banyak pustaka C (`libdrm`, `libpipewire`, `libdbus`), Redox OS menganut filosofi Plan 9 di mana seluruh layanan sistem diekspos sebagai **URL Schemes**:
- **Display Drivers (`vesad`, `virtio-gpud`, UEFI GOP):** Berjalan sebagai daemon userspace yang mengekspos framebuffer linear melalui scheme display.
- **Orbital (`orbital:` / `display:`):** Kompositor & window manager native Redox OS yang sepenuhnya ditulis dalam Rust (ringan, hanya beberapa ribu baris kode). Aplikasi membuka window melalui scheme `orbital:` / `display:` (via `orbclient` atau `winit`/`softbuffer`) dan berbagi buffer pixel langsung dengan kompositor.
- **Input Multiplexer (`inputd`):** Driver perangkat (`ps2d`, `usbhidd`) mengirim event mentah ke daemon `inputd`, yang kemudian meneruskan stream event terpadu ke **Orbital** untuk didistribusikan ke window yang sedang fokus.

### 4.2 Mengapa `subpixel-mcp` Sangat Cocok dengan Redox OS?
1. **Zero C-FFI di `subpixel-core`:** Karena `subpixel-core` tidak bergantung pada `libdrm`, `libpipewire`, `glibc`, atau C++ runtime, seluruh engine *tile hashing*, segmentasi byte, USSG, dan protokol MCP dapat dikompilasi ke target **`x86_64-unknown-redox`** dengan gesekan minimal.
2. **Akses Framebuffer Linear yang Alami:** Pada Redox OS, driver grafis dan Orbital bekerja langsung dengan **linear pixel framebuffer**—tidak ada kerumitan detiling vendor GPU seperti modifier `I915_FORMAT_MOD_Y_TILED` yang ditemui di Linux `i915`.
3. **Ekosistem Native Rust End-to-End:** Pengembang Redox OS dapat berkontribusi di `crates/subpixel-backend-redox` menggunakan Rust idiomatik berbasis *scheme file descriptors* (`open`/`read`/`write`), bukan wrapper C yang rawan *unsafe memory bugs*.
4. **Peluang Kontribusi Hulu ke Orbital:** Karena Orbital masih ringan dan belum memiliki tumpukan legacy seperti X11/AT-SPI2, komunitas dapat mendiskusikan penambahan **scheme inspeksi & input virtual ringan di Orbital** (mis. *damage region notification*, *window geometry read-only scheme*, dan *synthetic input scheme*), sehingga Redox OS berpotensi menjadi OS mikrokernel pertama yang *AI-agent-native* secara aman melalui capability-based scheme!

### 4.3 Batasan Realistis di Redox OS Saat Ini
- **JEPA Inference di Target Redox:** Runtime ML berbasis C++ seperti `onnxruntime` (`ort`) belum tentu tersedia mulus di Redox OS; karena itu jalur inference lokal di Redox lebih cocok memakai **Mode 0 (Zero-ML Byte-Delta + USSG)**, **model pure-Rust ringan (`candle` / tensor ops tanpa C++ FFI)**, atau **Mode 2 (offload predictor JEPA ke worker eksternal via TCP/HTTP)**.
- **Kematangan Ecosystem Crate Async:** Beberapa crate jaringan/async (`tokio`, `rmcp`) perlu verifikasi kompatibilitas `redox`/`relab`/`std::net` saat masuk tahap porting target Redox.
