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

1. **Arsitektur Backend PAL Lintas OS:** Kontribusi desain & PoC untuk adapter **Unix** (`subpixel-backend-unix`: Linux & FreeBSD/OpenBSD/NetBSD via `ext-image-copy-capture`, `PipeWire`, `libei`/`reis`, `X11`), **Windows** (`DXGI Desktop Duplication` + `IUIAutomation` + `SendInput`), **macOS** (`ScreenCaptureKit` + `AXUIElement`), dan **Redox OS** (`Orbital` / `display:` / `inputd` schemes).
2. **Validasi Protokol & Runtime Auto-Probe:** Menguji deteksi otomatis kemampuan compositor/OS tanpa konfigurasi manual dari pengguna, serta *graceful degradation* saat layer aksesibilitas/WM tidak ada.
3. **Benchmark Linearisasi Byte & GPU Tiling:** Data nyata performa `copy_with_damage` / `DXGI GetFrameDirtyRects` / linear framebuffer vs detiling GPU.
4. **Riset UI-JEPA:** Desain representasi *dual-branch encoder*, skema *dataset transition logging* yang aman privasi, dan evaluasi model ringan (ONNX INT8 / pure-Rust `candle`/`burn`).
5. **Keamanan Transport & Host Guardrails:** Masukan *threat modeling* untuk eksekusi input deterministik dan isolasi transport MCP jarak jauh yang aman.

---

## Alur Kontribusi

1. **Baca konteks cepat di [`.openkb/SHARED/`](./.openkb/README.md)** (terutama `decision-log.md` dan `poc-evaluation-gates.md`).
2. **Fork** repositori ini dan buat branch baru dari `main`:
   ```bash
   git checkout -b docs/topik-anda
   # atau untuk kode nantinya:
   git checkout -b feat/nama-fitur
   ```
3. **Opsional — Workflow & Evaluasi Anda Sendiri (`OpenKB`):**
   - Catatan lokal pribadi bisa ditaruh di `.openkb/PERSONAL/<username>/` (otomatis ter-ignore).
   - Jika ingin berbagi alur kerja agentic atau log evaluasi bertahap tim Anda kepada komunitas tanpa mengganggu riwayat `main`, Anda bebas mempublikasikannya di **orphan branch `openkb/<username>`** (lihat [`.openkb/TEMPLATE.md`](./.openkb/TEMPLATE.md)).
4. **Jaga kejelasan & kejujuran teknis:**
   - Sertakan lingkungan uji (OS, kernel, compositor, GPU, versi crate) saat melaporkan benchmark atau perilaku protokol.
   - Jangan pernah menyertakan kredensial, token API, atau tangkapan layar sensitif ke dalam commit atau dataset contoh.
5. **Buka Pull Request** dengan deskripsi singkat mengenai masalah yang diselesaikan, konteks riset terkait, dan cara memverifikasinya.

---

## Gaya Komunikasi Komunitas

Kita ingin ruang ini tetap **hangat, ingin tahu, teknis tapi rendah hati**. Tidak ada pertanyaan yang "terlalu mendasar"—entah Anda ahli kernel DRM, peneliti ML/JEPA, atau pengembang agen MCP yang baru mengenal Wayland.

Silakan baca [CODE_OF_CONDUCT.md](./CODE_OF_CONDUCT.md) untuk standar interaksi komunitas kami.
