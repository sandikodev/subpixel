---
title: "06 — Literatur Komunitas & Use Cases"
description: "Mengapa meninggalkan screenshot+VLM, kemampuan nyata pengguna, peran JEPA, dan glosarium."
section: "ecosystem"
order: 6
badge: "Primer"
---

Dokumen ini disusun sebagai bahan **edukasi, sosialisasi, dan literatur konsep** bagi komunitas developer, peneliti sistem, dan pengembang agen AI yang ingin memahami paradigma di balik `subpixel-mcp`.

---

## 1. Masalah Utama *Computer Use* Generasi Pertama (Screenshot + VLM)

Hampir semua sistem *computer use* populer saat ini bekerja dengan siklus berikut:

```text
Ambil Screenshot Penuh → Kompres PNG/JPEG → Encode Base64 → Kirim ke VLM (Cloud)
       ▲                                                               │
       └────── Eksekusi Klik (x, y) ◄── VLM Tebak Koordinat Visual ◄───┘
```

Pendekatan ini mudah dibuat sebagai prototipe, tetapi memiliki **lima bottleneck struktural**:

1. **Pemborosan Bandwidth & Token:** Setiap langkah mengirim ulang jutaan pixel (bahkan saat hanya 1 tombol atau 1 baris teks yang berubah).
2. **Latensi Tinggi:** Waktu terbuang untuk CPU/GPU readback, encoding PNG, transfer jaringan, dan tokenisasi gambar di model multimodal.
3. **Koordinat Probabilistik (Bukan Deterministik):** Model "menebak" letak tombol dari gambar, sehingga rentan meleset beberapa pixel pada UI padat atau font kecil.
4. **Buta Terhadap Struktur & Occlusion:** Dari gambar datar, agen sulit memastikan apakah sebuah elemen sedang *disabled*, berada di belakang popup notifikasi, atau hanya sekadar gambar statis.
5. **Tidak Punya Model Verifikasi Cepat:** Untuk tahu apakah klik tadi berhasil, agen harus mengambil screenshot penuh lagi dan bertanya ulang ke model.

---

## 2. Paradigma `subpixel-mcp`: *Byte-First, Structure-Second, JEPA-Guided*

Alih-alih memperlakukan komputer seperti video yang terus difoto, `subpixel-mcp` membaca layar **sebagai sistem grafis berlapis** dan menyajikannya ke model AI sebagai **graf keadaan terstruktur + telemetri perubahan**.

<div align="center">
  <img src="/subpixel/assets/paradigm-comparison.jpg" alt="Perbandingan Screenshot+VLM vs subpixel-mcp" width="88%" />
</div>

```text
┌───────────────────────────────────────────────────────────────────────────┐
│  1. LAYER AKUISISI BYTE (Tanpa Screenshot PNG/VLM)                         │
│     DMA-BUF / wlroots copy_with_damage / PipeWire                         │
│     → Hanya baca region berubah (damage rect) & hash tile 16×16           │
└───────────────────────────────────┬───────────────────────────────────────┘
                                    ▼
┌───────────────────────────────────────────────────────────────────────────┐
│  2. HYBRID STRUCTURAL GROUNDING                                           │
│     Gabungkan: Sway/Compositor Tree + AT-SPI2 Accessibility + Byte Boxes  │
│     → Menghasilkan USSG (Unified Screen Scene Graph) yang eksak & ringkas │
└───────────────────────────────────┬───────────────────────────────────────┘
                                    ▼
┌───────────────────────────────────────────────────────────────────────────┐
│  3. KERANGKA KEPUTUSAN JEPA (Joint-Embedding Predictive Architecture)     │
│     Encode state s_t (USSG + raw byte patch) → Prediksi s_hat_{t+1}       │
│     → Skor kandidat aksi & deteksi anomali/no-op pasca-aksi               │
└───────────────────────────────────┬───────────────────────────────────────┘
                                    ▼
┌───────────────────────────────────────────────────────────────────────────┐
│  4. EKSEKUSI INPUT DETERMINISTIK & CLOSED-LOOP VERIFICATION               │
│     Wayland virtual-pointer/keyboard atau /dev/uinput                     │
│     → Verifikasi delta lokal (<100ms) sebelum melapor balik ke agen       │
└───────────────────────────────────────────────────────────────────────────┘
```

### Tiga Pergeseran Cara Pandang untuk Komunitas

| Konsep | Cara Lama (Pixel-First / VLM) | Cara Baru (`subpixel-mcp`) |
|---|---|---|
| **Cara Melihat Layar** | Foto utuh tiap langkah | *Damage-driven byte delta* + pohon objek OS |
| **Cara Memilih Target** | Menebak koordinat dari gambar | Fusi bounding box compositor + AT-SPI2 + kontur byte |
| **Cara Berpikir & Memprediksi** | Rekonstruksi/generasi atau tanya VLM berulang | Prediksi transisi *latent state* (JEPA) tanpa generasi pixel |

---

## 3. Goal Nyata: Apa Saja yang Bisa Dilakukan Pengguna?

Dari perspektif pengguna akhir—baik yang menjalankan MCP ini secara lokal di agen terminal (seperti **Antigravity CLI**, **OpenCode**, **Claude**) maupun melalui **transport jaringan MCP** ke klien jarak jauh—arsitektur ini membuka lima kemampuan utama:

### 3.1 Mengendalikan Aplikasi Non-Browser & Canvas yang Tak Tersentuh Playwright
Alat otomasi web seperti Playwright atau Puppeteer hanya bekerja di dalam DOM browser. `subpixel-mcp` bekerja di level compositor dan buffer grafis OS, sehingga mampu mengoperasikan:
- **Aplikasi native OS mana pun & area tanpa semantic tree:** Terminal (`kitty`, `foot`), TUI (`helix`, `tmux`), aplikasi Win32/GTK/Qt/macOS/Orbital (Redox OS), hingga area **tanpa semantic tree sama sekali** seperti `<canvas>`, video player, *mirroring* Android (`scrcpy`), atau jendela emulator/VM (`winemu`), karena cabang **byte-level segmentation + JEPA patch** tetap memetakan struktur visualnya langsung dari buffer mentah.

### 3.2 Memakai Browser Asli Pengguna (Dengan Sesi, Cookie, & Proxy Aktif)
Banyak alur kerja nyata gagal di *headless browser* karena butuh login SSO, ekstensi, VPN lokal, atau domain internal (`.test` / `.remote`). Dengan `subpixel-mcp`, agen bekerja langsung pada browser utama yang sedang Anda buka—membaca struktur UI lewat `AT-SPI2` + validasi byte layar, lalu mengklik secara deterministik tanpa perlu membajak atau mereset profil browser.

### 3.3 QA & Pengujian Lintas-Aplikasi (*Cross-Window E2E*)
Agen dapat memantau beberapa window sekaligus dalam satu **USSG**:
- Mengisi form dan menekan tombol di Browser,
- Memantau popup notifikasi desktop (`mako`),
- Sekaligus membaca perubahan output di jendela terminal di sebelahnya—semuanya tanpa satu pun tangkapan layar PNG dikirim ke cloud.

### 3.4 *Remote Workstation Control* yang Hemat Bandwidth & Token
Saat dijalankan di atas transport jaringan MCP (*Streamable HTTP* / *SSE*), data yang mengalir hanyalah **JSON USSG + ringkasan delta (kilobyte)** alih-alih streaming gambar atau Base64 PNG (megabyte). Ini membuat kontrol workstation dari klien jarak jauh terasa responsif bahkan pada koneksi terbatas dan perangkat keras ringan (seperti CPU dual-core hemat daya).

### 3.5 *Reactive Waiting* & *Self-Correction* Tanpa Polling Buta
Agen tidak perlu menebak jeda waktu (`sleep 5s`). Lewat `screen_wait_change`, agen menunggu secara asinkron hingga byte pada region target benar-benar berubah. Setelah klik dilakukan, verifikasi lokal langsung mendeteksi apakah aksi menghasilkan:
- Perubahan state sesuai prediksi (**berhasil**),
- Tidak ada perubahan byte/fokus (**no-op / meleset**), atau
- Muncul dialog/overlay tak terduga (**unexpected popup / blocked**).

---

## 4. Memahami Peran JEPA Tanpa Kebingungan

Dalam komunitas AI, **JEPA (*Joint-Embedding Predictive Architecture*)** sering disalahartikan sebagai pengganti LLM. Dalam `subpixel-mcp`, perannya sangat jelas dan saling melengkapi:

- **LLM (Consumer Agent via MCP)** tetap menjadi **perencana tujuan tingkat tinggi** (*"isi formulir ini lalu kirim laporan"*).
- **JEPA Module** berperan sebagai **indera spasial-temporal & model intuisi UI**:
  - Mengubah sinyal campuran (node USSG + patch byte `BGRA` mentah) menjadi representasi state ringkas $s_t$.
  - Memperkirakan apakah kandidat aksi $a_t$ benar-benar akan membawa layar ke state baru yang diinginkan ($\hat{s}_{t+1}$) sebelum klik dieksekusi.
  - Mengukur jarak energi $\mathcal{E}(s_{t+1}, \hat{s}_{t+1})$ sesudah klik untuk mendeteksi kegagalan aksi dalam milidetik.

Bahkan sebelum modul JEPA penuh dilatih, **layer 1 (byte-delta) + layer 2 (hybrid USSG) + layer 4 (virtual input)** sudah memberikan MCP *computer use* deterministik yang siap pakai. JEPA kemudian menjadi akselerator kecerdasan untuk menangani area *opaque* dan verifikasi transisi kompleks.

---

## 5. Glosarium Singkat untuk Pembaca Baru

- **DRM/KMS (*Direct Rendering Manager / Kernel Mode Setting*):** Subsistem kernel Linux yang mengelola komunikasi ke GPU dan pengaturan display/framebuffer.
- **DMA-BUF:** Mekanisme kernel Linux untuk berbagi buffer memori GPU lintas proses secara *zero-copy* menggunakan file descriptor.
- **`wlroots` Screencopy / Export DMA-BUF:** Protokol Wayland untuk meminta frame buffer dan *damage region* langsung dari compositor seperti Sway/SwayFX.
- **AT-SPI2 (*Assistive Technology Service Provider Interface*):** Protokol D-Bus Linux yang mengekspos pohon widget UI (tombol, input, label, koordinat, state) untuk aksesibilitas.
- **USSG (*Unified Screen Scene Graph*):** Struktur graf terpadu buatan `subpixel-mcp` yang menggabungkan metadata compositor, AT-SPI2, dan segmentasi byte buffer.
- **JEPA (*Joint-Embedding Predictive Architecture*):** Arsitektur AI non-generatif yang memprediksi representasi abstrak keadaan masa depan di *latent space* tanpa merekonstruksi pixel.
- **MCP (*Model Context Protocol*):** Protokol terbuka berbasis JSON-RPC 2.0 agar agen AI dapat memanggil tool, membaca resource, dan berinteraksi dengan sistem eksternal secara terstandar.
- **`uinput` / `virtual-pointer` / `SendInput` / `CGEvent` / `inputd`:** Antarmuka injeksi input sintetis per platform di balik trait `InputSink`.
- **PAL (*Platform Abstraction Layer*):** Lapisan tipis 4 trait (`FrameSource`, `WindowTreeSource`, `SemanticTreeSource`, `InputSink`) yang memisahkan inti Rust OS-agnostic (`subpixel-core`) dari adapter Linux, Windows, macOS, dan **Redox OS** dengan *runtime auto-probe* dan *graceful degradation*.
- **Orbital (`orbital:` / `display:`):** Kompositor & display server native **Redox OS** yang ditulis 100% dalam Rust dan berkomunikasi lewat *URL schemes* (bersama `inputd` untuk multiplexer input).

---

## 6. Alur Belajar Seri Dokumen Ini

Jika Anda baru bergabung atau ingin meneliti bagian spesifik:
1. Mulai dari dokumen ini (**06**) untuk gambaran besar dan motivasi.
2. Baca [01-graphics-and-buffer-layer.md](/subpixel/docs/01-graphics-and-buffer-layer/) untuk menyelami cara membaca byte layar tanpa screenshot.
3. Baca [02-hybrid-structural-grounding.md](/subpixel/docs/02-hybrid-structural-grounding/) untuk memahami rekonsiliasi koordinat dan USSG.
4. Baca [03-jepa-decision-architecture.md](/subpixel/docs/03-jepa-decision-architecture/) untuk desain arsitektur JEPA.
5. Baca [04-deterministic-input-and-mcp-spec.md](/subpixel/docs/04-deterministic-input-and-mcp-spec/) untuk spesifikasi tool MCP dan injeksi input.
6. Baca [07-transport-deployment-and-security.md](/subpixel/docs/07-transport-deployment-and-security/) untuk transport MCP (`stdio` / *Streamable HTTP*), pola deployment, dan pengamanan sistem.
7. Baca [08-cross-platform-hal-and-redox.md](/subpixel/docs/08-cross-platform-hal-and-redox/) untuk arsitektur lintas OS (Windows, macOS, Linux/BSD multi-DE/WM, **Redox OS**), *runtime auto-probe*, dan *graceful degradation*.
8. Baca [09-os-display-taxonomy-and-capability-matrix.md](/subpixel/docs/09-os-display-taxonomy-and-capability-matrix/) untuk peta kata kunci & taksonomi lengkap dari level kernel/seat hingga compositor/accessibility.
9. Baca [10-industry-landscape-domain-workflows-and-mcp-decoupling.md](/subpixel/docs/10-industry-landscape-domain-workflows-and-mcp-decoupling/) untuk kajian posisi engine vs MCP socket, perbandingan dengan Claude/OpenAI/Manus/Antigravity, serta skenario **marketing & marketplace**.
10. Lihat [05-rust-crate-stack-and-research-roadmap.md](/subpixel/docs/05-rust-crate-stack-and-research-roadmap/) untuk workspace Rust dan roadmap eksperimen PoC.
