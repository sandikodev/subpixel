<div align="center">

<img src="./assets/hero-banner.jpg" alt="subpixel-mcp — Zero-Screenshot, Byte-First, JEPA-Guided Computer Use Banner" width="100%" />

<br /><br />

<img src="./assets/mascot-logo.jpg" alt="Pixi — Maskot subpixel-mcp" width="120" style="border-radius: 20px;" />

# subpixel-mcp

**Zero-Screenshot, Byte-First, Hybrid-Semantic & JEPA-Driven *Computer Use* MCP Server (Rust)**

[![Phase](https://img.shields.io/badge/Stage-Research_%26_Architecture_(Phase_0)-f59e0b?style=for-the-badge)](./docs/05-rust-crate-stack-and-research-roadmap.md)
[![Language](https://img.shields.io/badge/Target_Stack-Rust_%7C_Wayland_%7C_JEPA-ea580c?style=for-the-badge)](./docs/05-rust-crate-stack-and-research-roadmap.md)
[![Protocol](https://img.shields.io/badge/Protocol-MCP_(stdio_%2F_Streamable_HTTP)-14b8a6?style=for-the-badge)](./docs/04-deterministic-input-and-mcp-spec.md)
[![License: MIT](https://img.shields.io/badge/License-MIT-6366f1?style=for-the-badge)](./LICENSE)

[Mulai Membaca](#-kenapa-subpixel-mcp) • [Bisa Apa Saja?](#-bisa-apa-saja-nanti) • [Peta Literatur](#-peta-dokumen-riset--literatur-komunitas) • [Diskusi & Kontribusi](#-ikut-berdiskusi--berkontribusi)

</div>

---

## Mengapa `subpixel-mcp`?

Hampir semua sistem *computer use* hari ini memakai cara yang sama: ambil **screenshot penuh**, kompres ke PNG/JPEG, kirim ke model multimodal/VLM, lalu minta model menebak koordinat `(x, y)` dari gambar. Pendekatan ini boros token, lambat di transfer jaringan, rentan meleset beberapa pixel, dan harus memfoto ulang layar hanya untuk tahu apakah klik tadi berhasil.

`subpixel-mcp` membalik pendekatannya dengan turun ke **layer grafis dan subsistem OS di bawah layar**:

<div align="center">
  <img src="./assets/paradigm-comparison.jpg" alt="Screenshot+VLM vs subpixel-mcp Byte-First & Structural Graph" width="90%" />
  <br />
  <sub><em>Kiri: agen kelelahan mengunyah tumpukan screenshot statis. Kanan: agen membaca graf struktur UI, byte-delta subpixel, dan prediksi transisi state secara langsung.</em></sub>
</div>

1. **Akuisisi Byte Layar Zero-Copy:** Membaca buffer mentah langsung dari compositor/GPU (`DMA-BUF`, `wlroots` `screencopy` `copy_with_damage`, `PipeWire`, serta inspeksi `DRM/KMS`) untuk memetakan *damage region* dan struktur visual langsung dari byte buffer—tanpa encode PNG/JPEG.
2. **Hybrid Structural Grounding:** Menggabungkan segmentasi byte-buffer dengan metadata deterministik dari **Sway/wlroots IPC tree**, **Wayland surface/layer-shell geometry**, dan **AT-SPI2 accessibility tree** menjadi **Unified Screen Scene Graph (USSG)**.
3. **JEPA / V-JEPA Decision Framework:** Mengolah representasi state terstruktur + *raw byte patch* ke dalam ruang laten (*latent space*) menggunakan **Joint-Embedding Predictive Architecture (JEPA)**—memprediksi dampak aksi pada state berikutnya tanpa merekonstruksi pixel.
4. **Injeksi Input Deterministik:** Mengirimkan event pointer dan keyboard melalui protokol Wayland (`zwlr_virtual_pointer_manager_v1`, `zwp_virtual_keyboard_manager_v1`) maupun `/dev/uinput` (`evdev`) dengan verifikasi delta pasca-aksi dalam hitungan milidetik.

---

## Perbandingan Singkat

| Dimensi | Pendekatan Klasik (Screenshot + VLM) | Pendekatan `subpixel-mcp` |
|---|---|---|
| **Pipeline Frame** | Capture → Readback → Encode PNG → Base64 → Vision Tokens | Zero-copy DMA-BUF / `wl_shm` → Tile hash/delta → USSG + Latent Patch |
| **Grounding Koordinat** | Estimasi visual probabilistik (sering meleset) | Deterministik dari compositor rect + AT-SPI2 extents + kontur byte |
| **Pemodelan State** | Stateless per frame, foto ulang seluruh layar | Event-driven + delta tile + prediksi transisi state laten (JEPA) |
| **Efisiensi Remote (`supergateway`)** | Berat (megabyte gambar per langkah) | Ringan (kilobyte JSON terstruktur, cocok untuk Streamable HTTP / SSE) |
| **Verifikasi Aksi** | Harus screenshot ulang dan tanya VLM lagi | Cek energi prediksi $\hat{s}_{t+1}$ vs $s_{t+1}$ + byte delta region target |

---

## Bisa Apa Saja Nanti?

Dirancang agar berguna baik langsung dari CLI lokal (**Antigravity CLI / `agy`**, **OpenCode**, **Claude**) maupun lewat jaringan/web dengan **[`supercorp-ai/supergateway`](https://github.com/supercorp-ai/supergateway)**:

- **Mengendalikan Aplikasi Non-Browser & Canvas:** Terminal (`kitty`, `foot`), TUI (`helix`, `tmux`), GTK/Qt/Electron, hingga layar **tanpa semantic tree** (`<canvas>`, Android *mirroring* `scrcpy`, VM/emulator `winemu`).
- **Bekerja di Browser Asli Anda:** Langsung memakai profil Chrome yang sudah login dengan ekstensi, VPN, dan domain lokal—bukan headless browser kosong.
- **QA & Monitoring Lintas-Window:** Mengklik di browser sambil memantau notifikasi `mako` dan log terminal dalam satu *Unified Screen Scene Graph*.
- **Remote Workstation Assistant Hemat Token:** Melewati `supergateway` (`Streamable HTTP` / `SSE`) tanpa streaming video atau gambar penuh.
- **Reactive Waiting (`screen_wait_change`):** Menunggu perubahan byte nyata di region target daripada menebak `sleep`.

> Baca penjelasan lengkap & contoh skenario di **[06 — Literatur Komunitas & Use Cases](./docs/06-use-cases-and-community-primer.md)** dan **[07 — Panduan Integrasi `supergateway` & Keamanan](./docs/07-integration-supergateway-and-security.md)**.

---

## Target Lingkungan Referensi (`enigma`)

Seluruh desain riset ini di-*grounding* pada workstation nyata berdaya rendah sebagai baseline agar arsitekturnya terbukti ringan:

- **OS / Kernel:** Arch Linux (`7.2.9-zen1-1-zen`), Wayland
- **Compositor:** SwayFX `0.5.3` (`wlroots-0.19`)
- **Hardware:** Intel Celeron N4020 (2C/2T), Intel UHD Graphics 600 (Gemini Lake), 7.6 GiB RAM + 4 GiB zram
- **Subsistem Terverifikasi:** `/dev/dri/renderD128` (`libdrm`, `gbm`), `xdg-desktop-portal-wlr` + `libpipewire-0.3`, `at-spi2-registryd`, `/dev/uinput`

---

## Peta Dokumen Riset & Literatur Komunitas

### Seri Riset & Arsitektur Teknis
| Dokumen | Fokus Bahasan |
|---|---|
| [01-graphics-and-buffer-layer.md](./docs/01-graphics-and-buffer-layer.md) | Layer kernel/GPU/compositor (DRM/KMS, DMA-BUF, `wlroots` screencopy, PipeWire), masalah tiling Intel `i915`, dan ekstraksi struktur langsung dari raw byte buffer |
| [02-hybrid-structural-grounding.md](./docs/02-hybrid-structural-grounding.md) | Fusi Sway IPC tree, Wayland foreign-toplevel/layer-shell, AT-SPI2 D-Bus tree, rekonsiliasi DPI/koordinat, dan skema Unified Screen Scene Graph (USSG) |
| [03-jepa-decision-architecture.md](./docs/03-jepa-decision-architecture.md) | Desain arsitektur JEPA / V-JEPA untuk UI state transition, dual-encoder (structural + raw byte patch), energy-based action scoring, dan strategi compute di hardware terbatas |
| [04-deterministic-input-and-mcp-spec.md](./docs/04-deterministic-input-and-mcp-spec.md) | Injeksi input (`virtual-pointer`/`virtual-keyboard` vs `/dev/uinput`), spesifikasi tools/resources MCP, loop verifikasi pasca-aksi, dan guardrails keamanan |
| [05-rust-crate-stack-and-research-roadmap.md](./docs/05-rust-crate-stack-and-research-roadmap.md) | Stack crate Rust, integrasi C FFI (`gbm`/`pipewire`/`drm`), pertanyaan riset terbuka, dan roadmap eksperimen PoC (Fase 0–4) |

### Sosialisasi, Edukasi & Integrasi Ekosistem
| Dokumen | Fokus Bahasan |
|---|---|
| [06-use-cases-and-community-primer.md](./docs/06-use-cases-and-community-primer.md) | Literatur pengantar untuk komunitas: kritik pendekatan Screenshot+VLM, intuisi *Byte-First + Hybrid + JEPA*, skenario nyata, dan glosarium |
| [07-integration-supergateway-and-security.md](./docs/07-integration-supergateway-and-security.md) | Pola koneksi lokal (`stdio` untuk `agy`/`opencode`) maupun remote/web via [`supercorp-ai/supergateway`](https://github.com/supercorp-ai/supergateway) (`Streamable HTTP` / `SSE`), kompatibilitas klien, dan *threat model* keamanan |

---

## Ikut Berdiskusi & Berkontribusi

Proyek ini **terbuka untuk siapa saja**—baik Anda peneliti JEPA/ML, kontributor Rust/Wayland/`wlroots`, praktisi aksesibilitas AT-SPI2, maupun pengguna agen AI yang ingin mendiskusikan *computer use* generasi berikutnya!

- 💬 **Tanya jawab, ide liar, & diskusi konsep:** [GitHub Discussions](https://github.com/sandikodev/subpixel-mcp/discussions)
- 🔬 **Ajukan proposal riset / RFC:** Gunakan template *Research Proposal* di tab **Issues**
- 🖥️ **Laporkan kompatibilitas compositor/GPU Anda:** Gunakan template *Compositor & Hardware Report*
- 📖 **Panduan lengkap kontributor:** Baca [CONTRIBUTING.md](./CONTRIBUTING.md) dan [CODE_OF_CONDUCT.md](./CODE_OF_CONDUCT.md)

---

<div align="center">
  <sub>Dirilis di bawah <a href="./LICENSE">Lisensi MIT</a> • Diinisiasi oleh <a href="https://github.com/sandikodev">@sandikodev</a></sub>
</div>
