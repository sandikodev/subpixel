---
title: "01 — Layer Grafis & Akuisisi Byte Layar"
description: "Zero-copy DMA-BUF, Wayland screencopy, PipeWire, tiling Intel i915, dan segmentasi byte mentah."
section: "architecture"
order: 1
badge: "Layer 1"
---

Dokumen ini membedah lapisan-lapisan di bawah layar untuk menjawab pertanyaan utama: **bagaimana membaca byte tampilan layar secara langsung, deterministik, dan berlatensi rendah tanpa menghasilkan screenshot PNG/JPEG untuk VLM?**

> **Catatan Arsitektur Lintas OS:** Di dalam `subpixel-mcp`, seluruh mekanisme akuisisi di bawah ini dibungkus di balik trait universal **`FrameSource`** (lihat [08-cross-platform-hal-and-redox.md](/subpixel/docs/08-cross-platform-hal-and-redox/)). Di bawah ini dibahas implementasi mendalam pada stack Linux (`Wayland` / `PipeWire` / `DRM`) sebagai studi referensi awal, sementara trait yang sama langsung memetakan ke **DXGI Desktop Duplication** (`GetFrameDirtyRects`) di Windows, **ScreenCaptureKit** (`IOSurface`) di macOS, **XShm + XDamage** di X11, serta **scheme `display:` / `orbital:`** di **Redox OS**. Bagian **Pipeline Pengolahan Byte (§4)** bersifat **100% OS-agnostic**.

---

## 1. Peta Lapisan Grafis dari Aplikasi hingga Monitor (Studi Kasus Linux/Wayland)

```text
┌─────────────────────────────────────────────────────────────────────────┐
│ Aplikasi (GTK, Qt, Chromium, Kitty, Electron)                           │
│ Render ke buffer GPU (Vulkan/OpenGL/Skia) atau wl_shm (CPU buffer)      │
└───────────────────────────────┬─────────────────────────────────────────┘
                                │ wl_surface.commit (Buffer + Damage Rect)
                                ▼
┌─────────────────────────────────────────────────────────────────────────┐
│ Compositor Wayland (SwayFX / wlroots-0.19 + scenefx0.4)                 │
│ Menggabungkan (composite) seluruh surface + layer-shell + cursor        │
│ Memegang scene graph output & frame damage                              │
└───────────────┬───────────────────────────────────────┬─────────────────┘
                │                                       │
   Jalur A: wlroots protocols                Jalur B: PipeWire ScreenCast
   - zwlr_export_dmabuf_manager_v1           - xdg-desktop-portal-wlr
   - zwlr_screencopy_manager_v1              - Negotiated DMA-BUF / MemFd
   - ext-image-copy-capture-v1                          │
                │                                       │
                ▼                                       ▼
┌─────────────────────────────────────────────────────────────────────────┐
│ Kernel DRM/KMS + Driver i915 (Intel UHD 600 / GEM / DMA-BUF)            │
│ /dev/dri/card1 (KMS planes/CRTC) | /dev/dri/renderD128 (GBM/Vulkan)     │
└─────────────────────────────────────────────────────────────────────────┘
```

---

## 2. Evaluasi Sumber Akuisisi Byte Buffer

### 2.1 Jalur 1 — `wlroots` Screencopy & Export DMA-BUF (Prioritas Utama di SwayFX)
Pada compositor berbasis `wlroots-0.19` (seperti SwayFX di `enigma`), terdapat tiga protokol relevan:
1. **`zwlr_export_dmabuf_manager_v1`**
   - Mengekspos *file descriptor* **DMA-BUF** langsung dari output compositor tanpa menyalin frame ke CPU secara default.
   - Memberikan metadata presisi: `width`, `height`, `offset`, `stride`, `format` (mis. DRM FourCC `XR24`/`AR24`), dan `modifier` (tiling GPU).
   - **Kelebihan:** Zero-copy di sisi compositor; sangat cepat jika diproses di GPU (Vulkan/OpenGL compute) atau di-blit ke linear staging buffer.
2. **`zwlr_screencopy_manager_v1`** (dan penerus standarnya **`ext-image-copy-capture-v1`**)
   - Mendukung mode `copy_with_damage`: compositor hanya memberi sinyal dan menyalin ketika ada **region yang benar-benar berubah (damage rect)**, sekaligus menginformasikan buffer target `wl_shm` atau `linux-dmabuf`.
   - **Kelebihan:** Sangat krusial untuk desain kita — **damage-driven capture** menghilangkan polling frame statis dan langsung memberi koordinat area berubah $(x, y, w, h)$.

### 2.2 Jalur 2 — PipeWire + `xdg-desktop-portal-wlr` (Portabilitas Lintas Compositor)
- Bekerja di Sway, Hyprland, GNOME Mutter, maupun KDE KWin melalui D-Bus `org.freedesktop.portal.ScreenCast`.
- `PipeWire` menegosiasikan stream video (`SPA_VIDEO_FORMAT_BGRx` / `BGRA`) berbasis DMA-BUF atau `MemFd`, lengkap dengan metadata **`SPA_META_VideoDamage`** dan **`SPA_META_Cursor`**.
- **Trade-off:** Memicu dialog izin portal pada inisialisasi sesi pertama (kecuali dikonfigurasi token *restore* persisten di portal), namun paling aman untuk portabilitas jangka panjang.

### 2.3 Jalur 3 — Kernel DRM/KMS Plane Inspection (`/dev/dri/card1`)
- Menggunakan `DRM_IOCTL_MODE_GETRESOURCES`, `DRM_IOCTL_MODE_GETPLANE`, dan `DRM_IOCTL_MODE_GETFB2` untuk menginspeksi framebuffer hardware langsung pada CRTC/Plane aktif.
- **Kapan relevan & batasannya:**
  - `DRM_IOCTL_MODE_GETFB2` umumnya mensyaratkan hak `CAP_SYS_ADMIN` atau DRM master; tidak cocok sebagai jalur utama proses user-space unprivileged.
  - GPU Intel Gemini Lake (Gen9.5 / UHD 600) menggunakan framebuffer **terkompresi/tiled** (`I915_FORMAT_MOD_Y_TILED`, `Yf_TILED`, atau `Y_TILED_CCS`), sehingga membaca byte langsung via `mmap` dumb/GEM tanpa detiling menghasilkan urutan pixel acak.
  - **Kesimpulan riset:** Jalur DRM/KMS cocok sebagai *reference/diagnostic backend* atau saat berjalan di lingkungan kiosk/headless tanpa compositor, sedangkan jalur utama desktop adalah **`wlroots` DMA-BUF/copy-with-damage** atau **PipeWire**.

---

## 3. Tantangan Teknis Penting: GPU Tiling & Linearisasi Byte

Membaca byte mentah dari DMA-BUF pada Intel UHD 600 (`i915`) memiliki jebakan kritis yang wajib ditangani sejak desain awal:

1. **Tiled Memory Layout (`DRM_FORMAT_MOD_*`):**
   - Jika DMA-BUF memiliki modifier selain `DRM_FORMAT_MOD_LINEAR` (misalnya `I915_FORMAT_MOD_Y_TILED`), layout byte di memori tidak berurutan per baris (`row-major`).
   - **Solusi Arsitektur:**
     - **Opsi A (Linear Staging via `wl_shm` / `copy_with_damage`):** Meminta compositor/PipeWire menegosiasikan format linear (`DRM_FORMAT_MOD_LINEAR` / `wl_shm` `XRGB8888`) hanya untuk region yang mengalami damage. Pada resolusi `1366x768` (`~4.2 MB` per full frame, atau hanya puluhan KB per damage rect), ini sangat cepat di CPU.
     - **Opsi B (GPU Detile + Downsample Compute via `renderD128`):** Import DMA-BUF fd ke Vulkan/EGL (`VK_EXT_external_memory_dma_buf`), jalankan compute shader ringan di UHD 600 untuk: (1) detile ke linear buffer, (2) hitung hash/delta per tile 16x16, dan (3) turunkan patch tensor untuk JEPA encoder — lalu hanya memindahkan descriptor tile atau tensor kecil ke RAM CPU!

> **Pertanyaan Riset #1:** Di Intel UHD 600 + Celeron N4020, apakah lebih cepat melakukan `copy_with_damage` ke `wl_shm` linear buffer + SIMD CPU, atau import DMA-BUF ke Vulkan compute shader di `/dev/dri/renderD128`? Perlu benchmark empiris pada Fase 0/1.

---

## 4. Pipeline Pengolahan Byte Langsung (Tanpa Encode Gambar)

Begitu linear byte slice `&[u8]` (format `BGRA8888` / `BGRx8888`, 4 byte/pixel, stride `S`) tersedia untuk region terdampak `(x, y, w, h)`:

### 4.1 Tile-Based Dirty Detection & Delta Map
- Layar dibagi menjadi grid tile tetap, misalnya **16×16** atau **32×32 pixel** (untuk `1366x768`: grid `86×48` untuk 16×16 = `4.128` tile).
- Setiap tile dihitung hash cepat (mis. `xxhash` / `blake3` / SIMD FNV/CRC32C) atau XOR terhadap frame sebelumnya (`t - 1`).
- Hanya tile dengan `hash_t != hash_{t-1}` yang diteruskan ke tahap berikutnya. Jika tidak ada aksi dan hanya kursor berkedip, >98% layar diabaikan.

### 4.2 Ekstraksi Struktur Geometri dari Byte Mentah
Untuk area layar yang **tidak memiliki metadata aksesibilitas** (misalnya `<canvas>`, terminal kitty/foot, game, PDF viewer, atau WebView custom):
1. **Color & Luminance Histogram per Tile:** Klasifikasi cepat apakah tile berisi area datar/background, teks berfrekuensi tinggi, ikon/gambar, atau batas garis.
2. **Axis-Aligned Edge & Box Segmentation:** Pemindaian perubahan gradien horizontal/vertikal pada byte luma ($Y \approx (R + 2G + B) >> 2$) untuk mendeteksi kotak tombol, input field, border window, scrollbar, dan separator.
3. **Connected Component / Text-Line Clustering:** Mengelompokkan run-length pixel kontras tinggi menjadi *bounding box kandidat* `(x, y, w, h)` + *visual signature hash* (untuk mengenali elemen berulang lintas frame tanpa OCR berat).
4. **Pointer & Focus Verification:** Membaca area kecil di sekitar koordinat target (mis. patch `64×64` byte) untuk memverifikasi perubahan warna hover/focus ring sebelum dan sesudah event pointer.

---

## 5. Output Layer 1 (Byte Telemetry Struct)

Layer ini tidak pernah menghasilkan PNG/Base64 ke agent. Ia hanya memancarkan struktur Rust deterministik:

```rust
pub struct ByteFrameDelta {
    pub frame_seq: u64,
    pub timestamp_ns: u64,
    pub output_width: u32,
    pub output_height: u32,
    pub damage_rects: Vec<Rect>,
    pub dirty_tiles: Vec<DirtyTile>,       // koordinat grid + hash + statistik luma/edge
    pub candidate_boxes: Vec<VisualBox>,   // bounding box hasil segmentasi byte
    pub raw_patch_handle: Option<PatchSliceRef>, // pointer/slice untuk encoder JEPA
}
```
