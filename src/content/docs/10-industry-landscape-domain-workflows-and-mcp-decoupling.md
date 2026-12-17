---
title: "10 — Lanskap Industri, Domain & Dekoupling MCP"
description: "Posisi vs Claude/OpenAI/Muse/Manus/Antigravity, studi marketing/marketplace, dan Core vs MCP."
section: "ecosystem"
order: 10
badge: "Strategy"
---

Dokumen ini menyajikan kajian strategis bagi engineer dan peneliti yang mendalami proyek ini—mencakup **tiga hal krusial**:
1. **Kritik Arsitektural terhadap Label "MCP":** Mengapa proyek ini pada hakikatnya adalah **mesin persepsi & aktuasi GUI lintas-platform** (*engine*), sedangkan MCP hanyalah salah satu *socket* protokol untuk berbicara dengan *harness* agen LLM.
2. **Peta Perbandingan Lanskap Industri:** Bagaimana **Claude Desktop / Cowork**, **OpenAI CUA / Operator / Codex Desktop**, **Meta Muse**, **Manus**, dan **Google Antigravity App/IDE** mengimplementasikan *computer use* saat ini.
3. **Uji Tekan Domain Non-Developer (Marketing & Marketplace):** Bagaimana alur kerja nyata di luar dunia coding mengungkap celah teknis yang tidak terjawab oleh pendekatan screenshot maupun browser-only.

---

## 1. Kritik Arsitektural: MCP Hanyalah *Socket*, Bukan Proyeknya

Pertanyaan skeptis yang wajib diajukan sejak awal:
> *"Apakah proyek ini seharusnya tetap diposisikan sebagai 'server MCP', padahal MCP sendiri hanyalah protokol socket JSON-RPC untuk menyambungkan tool ke harness LLM?"*

**Jawabannya: Tidak seharusnya proyek ini terkurung oleh definisi MCP.**

Dalam ekosistem agen AI, **MCP (Model Context Protocol)** berada di posisi yang sama seperti **HTTP/REST** atau **gRPC**—ia adalah *lapisan transport & deklarasi skema* agar harness seperti Claude Desktop, Codex, Antigravity, OpenCode, atau IDE bisa memanggil tool eksternal. Jika seluruh proyek ini disamakan dengan "sekadar server MCP", ada dua risiko besar:
1. **Salah Fokus Rekayasa:** Engineer mengira tantangannya ada pada penulisan JSON-RPC wrapper, padahal 90% inovasi proyek ini berada di **subpixel byte-delta acquisition, hybrid USSG grounding, JEPA latent state predictor, dan deterministic input verification**.
2. **Risiko Ketergantungan Harness:** Jika di masa depan harness agen beralih ke native Rust SDK, Python SDK, gRPC daemon, atau protokol baru pasca-MCP, arsitektur yang terikat ke skema MCP akan sulit beradaptasi.

### Pemisahan Tegas: *Engine* vs *Harness Bindings*

```text
┌─────────────────────────────────────────────────────────────────────────┐
│ HARNESS & TRANSPORT BINDINGS (Adapter Tipis — Dapat Ditukar)            │
│  ├── subpixel-mcp       (JSON-RPC MCP: stdio / Streamable HTTP)         │
│  ├── subpixel-daemon    (Unix Socket / gRPC untuk orchestrator lokal)   │
│  ├── subpixel-cli       (CLI inspeksi, rekaman dataset, & otomasi skrip)│
│  └── subpixel-ffi / sdk (Rust crate API / C ABI / Python bindings)      │
└───────────────────────────────────▲─────────────────────────────────────┘
                                    │ Internal Typed API (USSG, Delta, Action)
┌─────────────────────────────────────────────────────────────────────────┐
│ CORE ENGINE (Jantung Proyek — Independen dari MCP & LLM Harness)        │
│  ├── subpixel-core      (Tile Delta, Byte Segmentation, USSG, PAL)      │
│  ├── subpixel-jepa      (Dual-Branch Latent Encoder & Transition Model) │
│  └── subpixel-safety    (Protected Surfaces, Kill-Switch, Audit Log)    │
└───────────────────────────────────▲─────────────────────────────────────┘
                                    │ 4 Trait PAL
┌─────────────────────────────────────────────────────────────────────────┐
│ PLATFORM BACKENDS (Unix/Wayland/PipeWire/X11, Windows, macOS, Redox OS) │
└─────────────────────────────────────────────────────────────────────────┘
```

### Posisi Penamaan Proyek (`subpixel` vs `subpixel-mcp`)
- Nama proyek & repositori resmi adalah **`subpixel`** (`github.com/sandikodev/subpixel`) — mencerminkan fokus sejatinya sebagai mesin persepsi subpixel/byte & aktuasi GUI lintas platform.
- Di dalam workspace Cargo (lihat [Dokumen 05](/subpixel/docs/05-rust-crate-stack-and-research-roadmap/)), **engine inti** berdiri mandiri di `subpixel-core` + `subpixel-jepa` + `subpixel-backend-*`, sementara **`subpixel-mcp`** diposisikan tegas sebagai **crate adapter MCP pertama** di atas engine tersebut—berdampingan dengan `subpixel-cli`, `subpixel-daemon` (Unix socket/gRPC), maupun SDK bahasa lain.

---

## 2. Peta Perbandingan Lanskap Industri *Computer Use*

Jika membandingkan berbagai sistem *computer use* yang sudah hadir di industri, terlihat jelas bahwa industri saat ini terbagi menjadi **tiga mazhab arsitektur utama**:

### Mazhab A — *Visual Screenshot-Action Loop* (Full Desktop via Pixel VLM)
- **Contoh Nyata:** **Anthropic Claude (*Computer Use* / *Claude Desktop Cowork*)** dan **OpenAI (*CUA* / *Operator* / *Codex Desktop*)**.
- **Cara Kerja:**
  1. Host atau sandbox VM mengambil **screenshot layar penuh** dan mengirimkannya ke model multimodal (VLM yang dilatih khusus untuk UI coordinate grounding).
  2. Model membaca piksel layar layaknya mata manusia, menebak koordinat `(x, y)` tombol/input, dan memancarkan tool call (`left_click`, `type`, `scroll`, `key`).
  3. Harness menerjemahkan perintah ke event OS (macOS Accessibility/CGEvent, Windows input, atau virtual display/X11 di VM Linux), lalu **mengambil screenshot baru** untuk memeriksa hasil aksi.
- **Karakteristik:** Generalisasi visual sangat luas (tidak butuh aksesibilitas maupun DOM), tetapi mahal di token/latensi gambar, rentan meleset pada tabel/UI padat, dan tidak memiliki model transisi state lokal yang cepat di luar VLM.

### Mazhab B — *Isolated Cloud VM + Dual-Browser Session Bridging*
- **Contoh Nyata:** **Meta *Muse* (*MuseWork* / *Muse Secure VM*)** dan **Manus**.
- **Cara Kerja:**
  - **Muse** memberi agen lingkungan VM Linux persisten yang terisolasi (*Muse Secure VM*) dengan browser dan desktop penuh untuk menjalankan tugas panjang tanpa menyentuh file pribadi host utama.
  - **Manus** menggabungkan *Cloud MicroVM Browser* dengan ekstensi **Local Browser Operator** (berbasis **Chrome DevTools Protocol / CDP**) agar agen bisa bekerja langsung di tab Chrome lokal milik pengguna yang sudah memiliki sesi login, cookie, dan lolos pemeriksaan bot.
- **Karakteristik:** Sangat praktis untuk alur kerja web yang terhalang login/2FA, namun komponen browser operatornya tetap hidup di dalam batas DOM/CDP browser—tidak menguasai aplikasi native non-browser di OS.

### Mazhab C — *IDE/App-Integrated Browser Subagent (CDP MCP)*
- **Contoh Nyata:** **Google Antigravity (*Antigravity App* & *Antigravity IDE `/browser`*)**.
- **Cara Kerja:**
  - **Antigravity App** menyediakan *built-in browser* terintegrasi dengan side-panel, tab paralel, dan fitur jeda (*pause-and-resume*) saat pengguna perlu login manual.
  - **Antigravity IDE** menggunakan subagent `/browser` yang terhubung ke Chrome lokal pengguna melalui **Chrome DevTools MCP**, mewarisi cookie/sesi lokal dan membaca *console log* langsung dalam konteks subagent terisolasi.
- **Karakteristik:** Ideal untuk verifikasi aplikasi web, UI playtesting, dan debugging frontend, tetapi memang sengaja dibatasi pada lingkup browser (bukan kendali desktop OS lintas aplikasi).

### Perbandingan Langsung dengan Pendekatan `subpixel`

| Dimensi | Mazhab A (Screenshot + VLM: Claude / OpenAI CUA) | Mazhab B & C (Browser CDP / Secure VM: Manus / Antigravity) | Pendekatan `subpixel` (*Byte-First + USSG + JEPA*) |
|---|---|---|---|
| **Sinyal Persepsi Utama** | Gambar PNG layar penuh setiap langkah | DOM tree / CDP / (atau screenshot VM) | **Linear byte-delta (`BGRA`) + OS Window Tree + Accessibility Tree** |
| **Cakupan Ruang Kerja** | Seluruh OS | Fokus Browser (atau Cloud VM terpisah) | **Seluruh OS lokal** (Browser asli + Terminal + Desktop Native + `scrcpy`/VM) |
| **Ketergantungan VLM** | Mutlak (tidak jalan tanpa model vision) | Rendah di DOM, butuh vision untuk canvas/gambar | **Opsional** (model teks biasa tetap bisa menggerakkan GUI lewat USSG + JEPA) |
| **Presisi Tabel/UI Padat** | Probabilistik (rawan meleset antar baris kecil) | Eksak di DOM HTML, buta di `<canvas>`/aplikasi native | **Eksak** lewat koordinat OS/A11y + konfirmasi kontur byte buffer |
| **Verifikasi Hasil Aksi** | Foto ulang layar → kirim ke VLM | Cek mutasi DOM / event halaman | **Cek delta byte region lokal & energi prediksi JEPA (<100ms)** |

---

## 3. Studi Kasus Domain Nyata: Marketing & Operasional Marketplace

Untuk menguji apakah arsitektur ini benar-benar dibutuhkan di luar kebutuhan developer, kita dapat melihat pola kerja pengguna **digital marketing, performance ads, dan operator marketplace** (TikTok Shop, Shopee, Tokopedia, Amazon, Meta/Google Ads).

Di domain ini, **API saja tidak cukup** (banyak portal supplier, Seller Center, dan ERP internal tidak menyediakan API lengkap), namun pendekatan *computer use* yang ada hari ini sering gagal di tiga titik:

### 3.1 Mengapa Marketing & Marketplace Memukul Tembok di Pendekatan Lama
1. **Tabel Padat & Input Berulang (Kalah di Screenshot-VLM):** Menginput atau memperbarui puluhan baris SKU, harga varian, dan margin di dashboard Seller Center/spreadsheet lewat screenshot berulang terasa sangat lambat, boros kuota token, dan rawan salah klik baris tabel yang berdekatan.
2. **Lompatan Lintas-Aplikasi Non-Browser (Kalah di Browser/CDP-Only):** Alur kerja nyata jarang berhenti di satu tab browser—operator terus berpindah antara **Browser (Seller Center / Ads Manager)**, **Spreadsheet lokal (Excel/LibreOffice Calc)**, **WhatsApp/Telegram Desktop**, **folder aset gambar**, hingga **aplikasi seller khusus HP** yang dijalankan lewat *mirroring* Android (`scrcpy`).
3. **Sesi Login, VPN & Anti-Bot Ketat (Kalah di Cloud Headless Browser):** Dashboard iklan dan toko membutuhkan sesi login aktif, IP/browser terpercaya, serta perangkat yang sudah terverifikasi 2FA.

### 3.2 Lima Alur Kerja Konkret yang Menuntut Kekuatan `subpixel`

| Alur Kerja | Apa yang Dilakukan Agen | Mengapa `subpixel` Lebih Unggul |
|---|---|---|
| **1. Operasional Katalog & Harga Seller Center** | Membaca daftar SKU dari CSV/Calc lokal, mencocokkan varian, mengisi form produk dan stok di Seller Center browser asli | Presisi koordinat sel/input deterministik (`USSG`), nol jeda upload screenshot berulang per field, dan bisa melintas dari aplikasi lokal ke browser. |
| **2. Audit Ulasan Kompetitor & Optimasi Listing** | Menelusuri halaman produk kompetitor di browser aktif user, mengekstrak keluhan ulasan bintang 1–3, menyusun revisi deskripsi & *size chart* | Membaca teks terstruktur langsung lewat Accessibility/USSG + memicu *reactive wait* (`screen_wait_change`) saat pagination/filter selesai dimuat. |
| **3. Daily Ads Health Check & UTM Setup (Meta/Google/TikTok Ads)** | Memantau kampanye dengan ROAS turun/CPA naik, menyalin metrik ke laporan, menyiapkan draf struktur adset + parameter UTM | Pengawasan tabel metrik padat tanpa salah baca angka akibat kompresi JPEG/PNG; tetap berhenti pada tahap *Draft* untuk persetujuan manusia. |
| **4. Pengumpulan Bukti Sengketa / Klaim Retur (*Dispute*)** | Mengumpulkan screenshot/data resi dari tab logistik, chat pembeli di WhatsApp/desktop, dan invoice PDF untuk diajukan banding | Mampu melompat mulus antar-window (Browser ↔ WhatsApp Desktop ↔ PDF Viewer) dalam satu *Scene Graph* terpadu. |
| **5. Interaksi Aplikasi Mobile-Only via `scrcpy`** | Mengoperasikan dashboard toko/chat yang hanya ada di aplikasi Android melalui window `scrcpy` di desktop | `scrcpy` tidak punya DOM maupun AT-SPI2; cabang **Raw Byte Segmentation + JEPA Patch** membaca tombol dan status layar langsung dari byte frame. |

### 3.3 Konsekuensi Teknis yang Wajib Diakomodasi Arsitektur Kita
Dari studi domain marketing & marketplace di atas, ada **4 kebutuhan rekayasa** yang harus masuk ke prioritas desain `subpixel-core`:
1. **Dukungan Grounding Tabel & Grid Padat:** Segmentasi byte + pengelompokan baris/kolom pada UI tabel agar koordinat setiap sel akurat tanpa membanjiri konteks token agen.
2. **Scrolling Delta Tracking:** Saat melakukan *scroll* pada daftar ulasan atau baris SKU, engine harus mampu membedakan *scroll translation* vs konten baru agar tidak mengira seluruh layar berubah total.
3. **Human-in-the-Loop (HITL) Gate Berbasis Intent/Region:** Sebelum mengeksekusi klik pada tombol berisiko finansial (*Publish Ad*, *Transfer*, *Ubah Harga Massal*, *Checkout*, *Hapus SKU*), guardrails harus mendukung mode **Confirm-Before-Act** di sisi host.
4. **Harness-Agnostic API:** Menyediakan tidak hanya `subpixel-mcp`, tetapi juga daemon/SDK sehingga workflow otomatis yang terpicu jadwal (mis. audit iklan pagi hari) tidak wajib lewat chat interaktif.
