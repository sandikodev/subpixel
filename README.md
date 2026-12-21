<div align="center">

<img src="./assets/hero-banner.jpg" alt="subpixel — Zero-Screenshot, Byte-First, JEPA-Guided Computer Use Banner" width="100%" />

<br /><br />

<img src="./assets/mascot-logo.jpg" alt="Pixi — Maskot subpixel" width="120" style="border-radius: 20px;" />

# subpixel

**Zero-Screenshot, Byte-First, Hybrid-Semantic & JEPA-Driven *Computer Use* Engine (Rust)**
*(dengan `subpixel-mcp` sebagai adapter MCP pertama; mendukung `stdio`, `Streamable HTTP`, Daemon IPC, CLI, maupun SDK)*

[![Phase](https://img.shields.io/badge/Stage-PoC_Working_(Gate_0--3_Verified)-10b981?style=for-the-badge)](./.openkb/SHARED/poc-evaluation-gates.md)
[![Language](https://img.shields.io/badge/Target_Stack-Rust_%7C_Linux_%7C_Windows_%7C_macOS_%7C_Redox_OS-ea580c?style=for-the-badge)](./docs/08-cross-platform-hal-and-redox.md)
[![Protocol](https://img.shields.io/badge/Adapter-MCP_(stdio_%2F_Streamable_HTTP)-14b8a6?style=for-the-badge)](./docs/04-deterministic-input-and-mcp-spec.md)
[![Docs](https://img.shields.io/badge/Website-sandikodev.github.io%2Fsubpixel-38bdf8?style=for-the-badge)](https://sandikodev.github.io/subpixel/)
[![License: MIT](https://img.shields.io/badge/License-MIT-6366f1?style=for-the-badge)](./LICENSE)

[Mulai Membaca](#-mengapa-subpixel) • [Bisa Apa Saja?](#-bisa-apa-saja-nanti) • [Peta Literatur](#-peta-dokumen-riset--literatur-komunitas) • [OpenKB & Evaluasi PoC](#-openkb--evaluasi-bertahap) • [Diskusi & Kontribusi](#-ikut-berdiskusi--berkontribusi)

</div>

---

## Mengapa `subpixel`?

Hampir semua sistem *computer use* hari ini memakai cara yang sama: ambil **screenshot penuh**, kompres ke PNG/JPEG, kirim ke model multimodal/VLM, lalu minta model menebak koordinat `(x, y)` dari gambar. Pendekatan ini boros token, lambat di transfer jaringan, rentan meleset beberapa pixel, dan harus memfoto ulang layar hanya untuk tahu apakah klik tadi berhasil.

> **Catatan Arsitektur Penting:** Proyek ini bernama **`subpixel`** — sebuah engine persepsi & aktuasi GUI lintas platform (`subpixel-core` + `subpixel-jepa`). **MCP (`subpixel-mcp`) hanyalah salah satu *socket* / adapter harness** untuk terhubung ke agen AI (Claude Desktop, Codex, Antigravity, OpenCode, dll.) — lihat kajian lengkapnya di **[Dokumen 10](./docs/10-industry-landscape-domain-workflows-and-mcp-decoupling.md)**.

`subpixel` membalik pendekatannya dengan turun ke **layer grafis dan subsistem OS di bawah layar**:

<div align="center">
  <img src="./assets/paradigm-comparison.jpg" alt="Screenshot+VLM vs subpixel Byte-First & Structural Graph" width="90%" />
  <br />
  <sub><em>Kiri: agen kelelahan mengunyah tumpukan screenshot statis. Kanan: agen membaca graf struktur UI, byte-delta subpixel, dan prediksi transisi state secara langsung.</em></sub>
</div>

1. **Akuisisi Byte Layar Zero-Copy (`FrameSource`):** Membaca buffer mentah langsung dari compositor/GPU (`Wayland screencopy`/`DMA-BUF`/`PipeWire`, `X11 XShm`, **Windows DXGI Desktop Duplication**, **macOS ScreenCaptureKit**, atau **Redox OS `display:`/`orbital:`**) untuk memetakan *damage region* dan struktur visual langsung dari byte buffer—tanpa encode PNG/JPEG.
2. **Hybrid Structural Grounding (`WindowTreeSource` + `SemanticTreeSource`):** Menggabungkan segmentasi byte-buffer dengan metadata struktural opsional (`swayipc`/`foreign-toplevel`/`EWMH`/`Win32`/`CGWindow`/`Orbital` + `AT-SPI2`/`IUIAutomation`/`AXUIElement`) menjadi **Unified Screen Scene Graph (USSG)**—dengan ***Graceful Degradation*** jika DE/WM atau OS tidak menyediakan metadata aksesibilitas.
3. **JEPA / V-JEPA Decision Framework:** Mengolah representasi state terstruktur + *raw byte patch* ke dalam ruang laten (*latent space*) menggunakan **Joint-Embedding Predictive Architecture (JEPA)**—memprediksi dampak aksi pada state berikutnya tanpa merekonstruksi pixel.
4. **Injeksi Input Deterministik (`InputSink`):** Mengirimkan event pointer dan keyboard lintas OS (`virtual-pointer`/`libei`/`uinput`/`XTest` di Linux, `SendInput` di Windows, `CGEventPost` di macOS, `inputd` di Redox OS) dengan verifikasi delta pasca-aksi dalam hitungan milidetik.

---

## Perbandingan Singkat

| Dimensi | Pendekatan Klasik (Screenshot + VLM) | Pendekatan `subpixel` |
|---|---|---|
| **Pipeline Frame** | Capture → Readback → Encode PNG → Base64 → Vision Tokens | Zero-copy DMA-BUF / `wl_shm` → Tile hash/delta → USSG + Latent Patch |
| **Grounding Koordinat** | Estimasi visual probabilistik (sering meleset) | Deterministik dari compositor rect + AT-SPI2 extents + kontur byte |
| **Pemodelan State** | Stateless per frame, foto ulang seluruh layar | Event-driven + delta tile + prediksi transisi state laten (JEPA) |
| **Efisiensi Remote / HTTP** | Berat (megabyte gambar per langkah) | Ringan (kilobyte JSON terstruktur, cocok untuk *Streamable HTTP* / *SSE*) |
| **Verifikasi Aksi** | Harus screenshot ulang dan tanya VLM lagi | Cek energi prediksi $\hat{s}_{t+1}$ vs $s_{t+1}$ + byte delta region target |

---

## Bisa Apa Saja Nanti?

Dirancang sebagai server MCP mandiri yang dapat dipakai langsung dari agen CLI/IDE lokal (**Antigravity CLI / `agy`**, **OpenCode**, **Claude**) maupun diekspos secara aman ke klien jarak jauh melalui transport standar MCP (*Streamable HTTP* / *SSE*):

- **Mengendalikan Aplikasi Non-Browser & Canvas:** Terminal (`kitty`, `foot`), TUI (`helix`, `tmux`), GTK/Qt/Electron, hingga layar **tanpa semantic tree** (`<canvas>`, Android *mirroring* `scrcpy`, VM/emulator `winemu`).
- **Bekerja di Browser Asli Anda:** Langsung memakai profil Chrome yang sudah login dengan ekstensi, VPN, dan domain lokal—bukan headless browser kosong.
- **QA & Monitoring Lintas-Window:** Mengklik di browser sambil memantau notifikasi `mako` dan log terminal dalam satu *Unified Screen Scene Graph*.
- **Remote Workstation Assistant Hemat Token:** Berjalan di atas transport MCP jaringan (*Streamable HTTP* / *SSE*) tanpa streaming video atau gambar penuh.
- **Reactive Waiting (`screen_wait_change`):** Menunggu perubahan byte nyata di region target daripada menebak `sleep`.

> Baca penjelasan lengkap, posisi dibanding Claude/OpenAI CUA/Manus/Antigravity, serta skenario nyata di domain non-developer (**marketing & marketplace**) pada **[06 — Literatur Komunitas & Use Cases](./docs/06-use-cases-and-community-primer.md)**, **[07 — Transport, Deployment & Keamanan](./docs/07-transport-deployment-and-security.md)**, dan **[10 — Kajian Lanskap Industri & Dekoupling dari MCP](./docs/10-industry-landscape-domain-workflows-and-mcp-decoupling.md)**.

---

## Arsitektur Lintas Platform & *Zero-Config Discovery*

`subpixel` **tidak mengikatkan intinya ke satu OS atau WM tertentu** dan **tidak memaksa user menulis konfigurasi deklaratif stack host secara manual**. Sekitar ~80% kode inti (`subpixel-core`: *tile delta*, segmentasi byte, USSG, JEPA) adalah **100% pure Rust OS-agnostic** tanpa C FFI wajib—sehingga kompatibel penuh hingga target native Rust seperti **Redox OS**.

Saat startup, *runtime capability probe* mendeteksi backend yang tersedia dan menerapkan *graceful degradation* otomatis:

| Platform / Stack | `FrameSource` | `WindowTreeSource` *(Opsional)* | `SemanticTreeSource` *(Opsional)* | `InputSink` |
|---|---|---|---|---|
| **Unix (Wayland Direct: `wlroots`/`Smithay`/`Aquamarine`)** | `ext-image-copy-capture-v1` / `wlr-screencopy` / `export-dmabuf` | `ext-foreign-toplevel` / `swayipc` | `AT-SPI2` (`zbus` / `AccessKit`) | `wlr-virtual-pointer` / `virtual-keyboard` |
| **Unix (GNOME/KDE/X11 — Linux & BSD)** | `PipeWire` + Portal / `XShm` + `XDamage` | Portal / `EWMH` | `AT-SPI2` (`zbus`) | **`libei`/`reis`** (`RemoteDesktop`) / `/dev/uinput` / `XTest` |
| **Windows (10/11)** | **DXGI Desktop Duplication** (`GetFrameDirtyRects`) | Win32 `EnumWindows` + `DwmGetWindowAttribute` | **UI Automation** (`IUIAutomation`) | Win32 **`SendInput`** |
| **macOS** | **ScreenCaptureKit** (`IOSurface`) | `CGWindowListCopyWindowInfo` | **`AXUIElement`** | **`CGEventPost`** |
| **Redox OS** *(Native Rust)* | Scheme **`display:` / `orbital:`** (`vesad`, `virtio-gpud`) | Handle window **Orbital** | Fallback murni Byte + JEPA *(atau scheme inspeksi)* | Daemon **`inputd`** / **Orbital** scheme |

> Selengkapnya di **[08 — Cross-Platform PAL, Zero-Config Discovery & Redox OS](./docs/08-cross-platform-hal-and-redox.md)** dan **[09 — Taksonomi OS/Display & Peta Kata Kunci](./docs/09-os-display-taxonomy-and-capability-matrix.md)**.

---

## Quick Start & Pasang di Agent Harness Anda

Repositori memiliki **`subpixel-core`**, **`subpixel-backend-unix`** (auto-probe **Sway/SwayFX**, **Hyprland**, & compositor **wlroots** via `zwlr_foreign_toplevel_manager_v1` + `AT-SPI2`), dan **`subpixel-mcp`** yang terverifikasi nyata di `enigma` (median tile-hash `1.045 ms`, grounding USSG `11.10 ms` / `3.2 KB`, klik→verifikasi `54.2 ms` di headless Sway + GTK3, protokol MCP `2025-03-26` / `2024-11-05`).

### 1. Build & Pasang ke `~/.local/bin`

```bash
git clone https://github.com/sandikodev/subpixel.git
cd subpixel
./scripts/install.sh
```

`install.sh` otomatis membangun binary `--release`, memasangnya ke `~/.local/bin/subpixel-mcp`, menjalankan **`subpixel-mcp doctor`**, lalu mencetak konfigurasi siap pakai untuk harness Anda.

### 2. Cek Kesiapan Host (`doctor`) & Inspeksi 1-Shot (`observe`)

```bash
subpixel-mcp doctor          # Verifikasi FrameSource, WindowTreeSource, AT-SPI2, InputSink
subpixel-mcp observe         # Lihat snapshot USSG JSON langsung tanpa PNG
subpixel-mcp setup --client all
```

### 3. Daftarkan ke Agent Harness

| Agent Harness | Perintah / Konfigurasi (`stdio` Lokal) |
|---|---|
| **Antigravity CLI (`agy`)** | `agy mcp add subpixel ~/.local/bin/subpixel-mcp` |
| **OpenAI Codex CLI** | `codex mcp add subpixel -- ~/.local/bin/subpixel-mcp` |
| **OpenCode** (`~/.config/opencode/opencode.json`) | `"mcp": { "subpixel": { "type": "local", "command": ["~/.local/bin/subpixel-mcp"], "enabled": true } }` |
| **Claude Desktop / Cursor / VS Code** | `"mcpServers": { "subpixel": { "command": "~/.local/bin/subpixel-mcp", "args": ["--record-transitions", "/tmp/subpixel-transitions.jsonl"] } }` |

**Mode Streamable HTTP (Lokal atau Remote dengan Bearer Auth):**

```bash
# Loopback lokal
subpixel-mcp serve --transport streamable-http --listen 127.0.0.1:8787

# Remote (wajib --allow-remote + Bearer token; sediakan /healthz dan Mcp-Session-Id)
SUBPIXEL_MCP_TOKEN="ganti-token-panjang" \
  subpixel-mcp serve --transport streamable-http --listen 0.0.0.0:8787 --allow-remote
```

### 4. Menjalankan Unit Test & E2E Lokal

```bash
cargo test --workspace                                       # Unit test core, backend, MCP
python3 crates/subpixel-mcp/tests/test_mcp_protocol_and_http.py  # MCP 2025-03-26 + HTTP + Bearer auth
python3 crates/subpixel-mcp/tests/e2e_headless_sway.py           # Closed-loop click/type/guardrails GTK3
cargo run --release -p subpixel-backend-unix --bin gate0-probe   # Benchmark Gate 0
cargo run --release -p subpixel-backend-unix --bin gate1-ussg    # Benchmark Gate 1 USSG
```

---

## Target Lingkungan Referensi Awal (`enigma`)

Untuk eksperimen PoC Fase 0–2 sebelum ekspansi backend lintas OS, riset awal diukur pada workstation Linux berdaya rendah sebagai baseline performa:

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
| [05-rust-crate-stack-and-research-roadmap.md](./docs/05-rust-crate-stack-and-research-roadmap.md) | Cargo Workspace (`subpixel-core`, `subpixel-mcp`, `subpixel-backend-*`), stack crate Rust lintas OS, dan roadmap eksperimen PoC (Fase 0–4) |

### Sosialisasi, Edukasi & Arsitektur Lintas OS
| Dokumen | Fokus Bahasan |
|---|---|
| [06-use-cases-and-community-primer.md](./docs/06-use-cases-and-community-primer.md) | Literatur pengantar untuk komunitas: kritik pendekatan Screenshot+VLM, intuisi *Byte-First + Hybrid + JEPA*, skenario nyata, dan glosarium |
| [07-transport-deployment-and-security.md](./docs/07-transport-deployment-and-security.md) | Transport native MCP (`stdio` & *Streamable HTTP*/*SSE* via `rmcp`), opsi bridge eksternal, *threat model*, dan guardrails keamanan host |
| [08-cross-platform-hal-and-redox.md](./docs/08-cross-platform-hal-and-redox.md) | Desain **Platform Abstraction Layer (PAL)**, *zero-config runtime probe*, *graceful degradation* lintas DE/WM/Windows/macOS, dan kesiapan target native Rust **Redox OS** |
| [09-os-display-taxonomy-and-capability-matrix.md](./docs/09-os-display-taxonomy-and-capability-matrix.md) | Taksonomi 7 lapis (Kernel/Seat/Init/DM/Display/DE/WM), peta kata kunci presisi (`libseat`, `libei`/`reis`, `AccessKit`, `wscons`, `Smithay`), status porting *BSD & Redox OS, dan pohon keputusan probe |
| [10-industry-landscape-domain-workflows-and-mcp-decoupling.md](./docs/10-industry-landscape-domain-workflows-and-mcp-decoupling.md) | Kajian strategis: memisahkan **Core Engine** dari **MCP Socket**, peta perbandingan industri (Claude Cowork, OpenAI CUA/Codex, Meta Muse, Manus, Antigravity), serta uji tekan workflow **marketing & marketplace** |
| [11-critical-review-and-tiered-hybrid-pivot.md](./docs/11-critical-review-and-tiered-hybrid-pivot.md) | **Tinjauan Kritis Ilmiah (21 Des 2026):** audit jujur kode `subpixel` (`main@ebecc00`), sintesis paper 2025–2026 (`OSWorld-Verified`, `UFO2`, `GUI-JEPA`, `GUI-Actor`, `ShowUI`, `OpenCUA`), dan pivot ke arsitektur **Tiered Hybrid Router** |

---

## OpenKB & Evaluasi Bertahap

Repositori ini menerapkan protokol **[OpenKB (`.openkb/`)](./.openkb/README.md)** agar AI agent dan developer memiliki acuan bersama yang ringkas:

- **[`.openkb/SHARED/poc-evaluation-gates.md`](./.openkb/SHARED/poc-evaluation-gates.md)** — Kriteria lulus (*stage gates*) bertahap Fase 0–4 dengan target metrik nyata.
- **[`.openkb/SHARED/agentic-closed-loop.md`](./.openkb/SHARED/agentic-closed-loop.md)** — Blueprint 21+ peran agen dalam 5 Squad untuk membangun & menguji proyek secara *closed-loop* (netral terhadap harness).
- **[`.openkb/SHARED/decision-log.md`](./.openkb/SHARED/decision-log.md)**, **[`glossary.md`](./.openkb/SHARED/glossary.md)**, & **[`references.md`](./.openkb/SHARED/references.md)** — Konteks cepat untuk agen dan kontributor.
- **Kebebasan Workflow Kontributor:** Simpan catatan & skrip harness pribadi secara lokal di `.openkb/PERSONAL/<username>/` (gitignored), **atau** bagikan workflow/evaluasi tim Anda secara publik di **orphan branch `openkb/<username>`** (contoh implementasi `agy`: [`openkb/sandikodev`](https://github.com/sandikodev/subpixel/tree/openkb/sandikodev)).

---

## Ikut Berdiskusi & Berkontribusi

Proyek ini **terbuka untuk siapa saja**—baik Anda peneliti JEPA/ML, pengembang backend **Linux (Wayland/X11)**, **Windows (DXGI/UIA)**, **macOS (ScreenCaptureKit/AX)**, **Redox OS (Orbital/Schemes)**, maupun pengguna agen AI yang ingin mendiskusikan *computer use* generasi berikutnya!

- 💬 **Tanya jawab, ide liar, & diskusi konsep:** [GitHub Discussions](https://github.com/sandikodev/subpixel/discussions)
- 🌐 **Situs Dokumentasi Publik (Astro + Tailwind):** [`gh-pages`](https://github.com/sandikodev/subpixel/tree/gh-pages) / [sandikodev.github.io/subpixel](https://sandikodev.github.io/subpixel/)
- 🔬 **Ajukan proposal riset / RFC:** Gunakan template *Research Proposal* di tab **Issues**
- 🖥️ **Laporkan kompatibilitas compositor/GPU Anda:** Gunakan template *Compositor & Hardware Report*
- 📖 **Panduan lengkap kontributor:** Baca [CONTRIBUTING.md](./CONTRIBUTING.md) dan [CODE_OF_CONDUCT.md](./CODE_OF_CONDUCT.md)

---

<div align="center">
  <sub>Dirilis di bawah <a href="./LICENSE">Lisensi MIT</a> • Diinisiasi oleh <a href="https://github.com/sandikodev">@sandikodev</a></sub>
</div>
