# Berkontribusi di `subpixel-mcp`

Selamat datang! Terima kasih sudah tertarik ikut membangun, meneliti, dan berdiskusi di **`subpixel-mcp`**.

Proyek ini masih berada di tahap **riset arsitektur & eksplorasi sistem (Fase 0)** menuju implementasi Rust. Justru di tahap inilah kontribusi pemikiran, eksperimen kecil, koreksi teknis, dan diskusi terbuka dari komunitas sangat berarti.

---

## Ruang Diskusi & Kolaborasi

| Kebutuhan Anda | Tempat Terbaik |
|---|---|
| Ide arsitektur baru, tanya konsep JEPA/Wayland/DMA-BUF, *brainstorming* | **GitHub Discussions** |
| Mengajukan proposal eksperimen / RFC terstruktur | **Issue Template: Research Proposal / RFC** |
| Melaporkan hasil uji compositor (`Sway`, `Hyprland`, `River`, `GNOME`, `KDE`) atau GPU (`Intel`, `AMD`, `NVIDIA`) | **Issue Template: Compositor & Hardware Report** |
| Perbaikan typo, diagram, klarifikasi dokumen, atau bug | **Issue / Pull Request** |

---

## Apa yang Sedang Paling Dibutuhkan?

1. **Validasi Protokol Lintas Compositor:** Menguji ketersediaan protokol `wlroots` (`screencopy`, `export-dmabuf`, `virtual-pointer`, `virtual-keyboard`) dan `ext-image-copy-capture-v1` di berbagai compositor Wayland.
2. **Benchmark Linearisasi DMA-BUF & GPU Tiling:** Data nyata performa `wl_shm` `copy_with_damage` vs detiling via Vulkan/GBM pada GPU Intel, AMD, dan NVIDIA.
3. **Observasi AT-SPI2 Dunia Nyata:** Pemetaan quirk koordinat & *lazy accessibility init* pada Chrome, Firefox, Electron, Tauri, dan Qt/GTK di Wayland.
4. **Riset UI-JEPA:** Desain representasi *dual-branch encoder*, skema *dataset transition logging* yang aman privasi, dan evaluasi model ringan (ONNX INT8 / Candle / Burn).
5. **Keamanan Transport & Host Guardrails:** Masukan *threat modeling* untuk eksekusi input deterministik dan isolasi transport MCP jarak jauh yang aman.

---

## Alur Kontribusi

1. **Fork** repositori ini dan buat branch baru dari `main`:
   ```bash
   git checkout -b docs/topik-anda
   # atau untuk kode nantinya:
   git checkout -b feat/nama-fitur
   ```
2. **Jaga kejelasan & kejujuran teknis:**
   - Sertakan lingkungan uji (OS, kernel, compositor, GPU, versi crate) saat melaporkan benchmark atau perilaku protokol.
   - Jangan pernah menyertakan kredensial, token API, atau tangkapan layar sensitif ke dalam commit atau dataset contoh.
3. **Buka Pull Request** dengan deskripsi singkat mengenai masalah yang diselesaikan, konteks riset terkait, dan cara memverifikasinya.

---

## Gaya Komunikasi Komunitas

Kita ingin ruang ini tetap **hangat, ingin tahu, teknis tapi rendah hati**. Tidak ada pertanyaan yang "terlalu mendasar"—entah Anda ahli kernel DRM, peneliti ML/JEPA, atau pengembang agen MCP yang baru mengenal Wayland.

Silakan baca [CODE_OF_CONDUCT.md](./CODE_OF_CONDUCT.md) untuk standar interaksi komunitas kami.
