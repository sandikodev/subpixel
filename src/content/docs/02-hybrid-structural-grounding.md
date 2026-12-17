---
title: "02 — Hybrid Structural Grounding & USSG"
description: "Fusi metadata compositor, AT-SPI2/UIA/AXUI, rekonsiliasi koordinat, dan Unified Screen Scene Graph."
section: "architecture"
order: 2
badge: "Layer 2"
---

Membaca byte layar saja tidak cukup jika OS dan compositor sebenarnya sudah memiliki **struktur pohon objek yang eksak**. Sebaliknya, mengandalkan metadata OS saja akan gagal pada aplikasi atau OS yang tidak mengekspos pohon aksesibilitas (misalnya terminal, game, `<canvas>`, WM minimalis, atau **Redox OS**).

Karena itu `subpixel-mcp` menggabungkan **sumber metadata struktural opsional** (`WindowTreeSource` + `SemanticTreeSource` di balik PAL) dengan **hasil segmentasi byte buffer wajib** (`FrameSource`, Dokumen 01) ke dalam satu graph terpadu: **Unified Screen Scene Graph (USSG)**—dengan jaminan ***Graceful Degradation*** bila salah satu layer struktural tidak tersedia.

---

## 1. Sumber Metadata Struktural (PAL & Studi Kasus Referensi)

| Trait PAL | Linux (`wlroots`/SwayFX) | Linux (Umum / X11) | Windows | macOS | Redox OS |
|---|---|---|---|---|---|
| `WindowTreeSource` *(opsional)* | `swayipc` / `ext-foreign-toplevel-list` | Portal / `EWMH` | `EnumWindows` + `DwmGetWindowAttribute` | `CGWindowListCopyWindowInfo` | Handle window `orbital:` |
| `SemanticTreeSource` *(opsional)* | `AT-SPI2` (`zbus`) | `AT-SPI2` (`zbus`) | `IUIAutomation` (COM) | `AXUIElement` | Kosong (*fallback* ke Byte+JEPA) |

Berikut detail implementasi pada stack referensi Linux/SwayFX:

### 1.1 Sumber A — Compositor Tree (`swayipc` / wlroots protocols)
Melalui socket IPC Sway (`SWAYSOCK`) atau protokol Wayland (`ext-foreign-toplevel-list-v1`, `zwlr_foreign_toplevel_manager_v1`):
- **Output & Workspace:** resolusi fisik, skala (`scale`), posisi virtual multi-monitor, workspace aktif.
- **Window / Container Tree:**
  - `rect` (total area container), `window_rect` (area konten klien tanpa dekorasi), `deco_rect` (titlebar).
  - `focused`, `visible`, `floating` vs `tiling`, `fullscreen_mode`.
  - Identitas aplikasi: `app_id`, `window_properties.class`, `pid`, `marks`.
- **Layer-Shell Surfaces (`zwlr_layer_shell_v1`):** Menangkap overlay non-window seperti `waybar`, `rofi`, `mako` notification popups, dan lockscreen.

### 1.2 Sumber B — Accessibility Tree via D-Bus (`AT-SPI2`)
Di `enigma`, `at-spi-bus-launcher` dan `at-spi2-registryd` sudah aktif. Melalui crate `zbus` + `atspi` di Rust:
- Mengakses pohon widget aplikasi GTK3/GTK4, Qt5/Qt6, Firefox, serta Chromium/Electron (bila flag accessibility aktif).
- Data yang diekstrak secara deterministik:
  - **Role:** `PushButton`, `Text`, `Entry`, `MenuItem`, `Link`, `CheckBox`, `DocumentWeb`, dll.
  - **Name / Description / Value:** teks tombol, placeholder, URL, nilai slider/input.
  - **States:** `Enabled`, `Focused`, `Focusable`, `Visible`, `Showing`, `Editable`, `Checked`.
  - **Extents (`Component::get_extents`):** bounding box `(x, y, width, height)` dalam koordinat layar atau window.
  - **Actions (`Action` interface):** daftar aksi semantik bawaan (mis. `click`, `activate`, `toggle`) bila tersedia.

> **Catatan Kritis AT-SPI2 & AccessKit:** Tidak semua aplikasi mengisi AT-SPI2 dengan konsisten. Misalnya Chrome/Electron kadang mengaktifkan mode a11y penuh hanya setelah ada klien AT-SPI yang mendaftar (*accessibility lazy-init*), dan koordinat AT-SPI2 di Wayland XWayland vs native Wayland bisa memiliki offset atau skala DPI berbeda. Di sisi lain, aplikasi UI modern berbasis Rust/GPU (`egui`, `Slint`, `Bevy`, `Xilem`) yang memakai **`AccessKit`** otomatis menjembatani pohon aksesibilitas mereka ke `AT-SPI2` (`accesskit_unix`), `IUIAutomation` (`accesskit_windows`), dan `NSAccessibility` (`accesskit_macos`), sehingga langsung terbaca oleh `SemanticTreeSource` tanpa dukungan khusus per toolkit.

### 1.3 Sumber C — Byte-Level Candidate Boxes (Dokumen 01)
Untuk window atau region yang:
- Pohon AT-SPI2-nya kosong/dangkal (mis. `kitty`, `foot`, `canvas`, video player, AppImage/Flutter/custom UI), atau
- Memiliki sub-region dinamis yang berubah di byte buffer (`dirty_tiles`) tanpa node AT-SPI2 yang cocok,

maka `ByteFrameDelta.candidate_boxes` mengisi celah struktural dengan bounding box geometris dan patch byte mentah.

---

## 2. Coordinate Reconciliation Engine (Rekonsiliasi Koordinat)

Salah satu sumber kegagalan terbesar sistem *computer use* adalah ketidaksesuaian sistem koordinat antar layer:

| Layer | Sistem Koordinat | Faktor Penyesuaian |
|---|---|---|
| **Compositor Global (Sway)** | Logical pixels `(0..W_logical, 0..H_logical)` | Mengikuti `output.rect` dan `scale` |
| **DMA-BUF / Screencopy Buffer** | Physical pixels `(0..W_phys, 0..H_phys)` | `phys = logical * output_scale` |
| **Window Content (`window_rect`)** | Global logical coords termasuk offset bar/border | Perlu dikurangi `deco_rect` / border Sway |
| **AT-SPI2 Extents** | Bisa global logical, window-relative, atau physical (tergantung toolkit/XWayland) | Perlu kalibrasi silang terhadap `window_rect` |
| **`/dev/uinput` Absolute Pointer** | Range integer terkalibrasi (mis. `0..32767`) atau virtual output | Mapping proporsional terhadap total bounding box seluruh output |
| **`zwlr_virtual_pointer_v1`** | Logical output coords atau normalized `motion_absolute(x, y, extent_w, extent_h)` | Langsung selaras dengan Sway output |

### Algoritma Fusi Spasial (Reconciliation Pipeline)
1. **Anchor ke `SwayOutput` & `window_rect`:** Setiap window aktif dipetakan ke kotak global yang pasti dari compositor.
2. **Spatial Clipping & Z-Order Occlusion:** Elemen AT-SPI2 atau `candidate_box` dari window di belakang (*occluded*) oleh window/popup di atasnya (`layer-shell` seperti Rofi/Mako atau floating window) otomatis ditandai `occluded: true` atau dipangkas dari target aksi yang valid.
3. **Cross-Validation Byte Buffer:** Sebelum koordinat elemen AT-SPI2 dianggap valid, engine mengecek apakah di region `(x, y, w, h)` pada raw byte buffer benar-benar terdapat kontras/konten visual (bukan area kosong transparan akibat bug offset toolkit).
4. **Confidence Score per Node:**
   - `1.0`: Cocok antara AT-SPI2 + window bounds + kontur byte buffer.
   - `0.7`: Hanya AT-SPI2 (tanpa konfirmasi kontur jelas) atau hanya segmentasi byte buffer.
   - `0.4`: Heuristik posisi / patch laten semata.

---

## 3. Unified Screen Scene Graph (USSG)

Hasil fusi disusun menjadi struktur graf ringkas yang hemat token untuk MCP tool response sekaligus siap di-encode oleh modul JEPA:

```json
{
  "frame_seq": 1042,
  "output": { "name": "eDP-1", "logical": [1366, 768], "physical": [1366, 768], "scale": 1.0 },
  "active_window": { "id": 14, "app_id": "google-chrome", "rect": [0, 33, 1366, 735] },
  "overlays": [
    { "namespace": "waybar", "rect": [0, 0, 1366, 33] }
  ],
  "nodes": [
    {
      "uid": "n_84a1",
      "source": "hybrid(atspi+byte)",
      "role": "push_button",
      "label": "Submit",
      "rect": [612, 420, 96, 36],
      "center": [660, 438],
      "states": ["enabled", "visible"],
      "byte_sig": "0x9f3c21a0",
      "confidence": 0.98
    },
    {
      "uid": "n_b019",
      "source": "byte_segment",
      "role": "visual_region",
      "rect": [120, 200, 480, 180],
      "dirty": true,
      "patch_id": "p_17",
      "confidence": 0.72
    }
  ]
}
```

---

## 4. Pertanyaan Riset Terbuka untuk Dokumen 02

1. **Lazy-Activation AT-SPI2 di Chromium/Electron & Tauri:** Bagaimana perilaku aktual Chrome di `enigma` terhadap `atspi` tanpa flag `--force-renderer-accessibility` vs saat `at-spi2-registryd` dihubungi?
2. **Wayland Layer-Shell & SwayFX Corner Radius / Blur:** Apakah efek SwayFX (`corner_radius`, `blur`, shadow) menggeser atau memengaruhi bounding box `window_rect` di `swayipc` vs buffer `screencopy`?
3. **Budget Latensi Fusi:** Berapa milidetik traversal AT-SPI2 untuk DOM Chrome yang besar, dan bagaimana strategi *focused-window-only + incremental cache* agar query USSG selesai di bawah **10–25 ms**?
