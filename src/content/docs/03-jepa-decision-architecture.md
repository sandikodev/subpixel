---
title: "03 — Kerangka Keputusan JEPA / V-JEPA"
description: "Dual-branch latent encoder, action-conditioned predictor, verifikasi energi, dan deployment edge."
section: "architecture"
order: 3
badge: "Layer 3"
---

Dokumen ini memformalkan bagaimana data dari layer byte (Dokumen 01) dan struktur USSG (Dokumen 02) diproses memakai paradigma **JEPA (Joint-Embedding Predictive Architecture)** agar AI agent dapat merencanakan, memilih, dan memverifikasi aksi *computer use* **tanpa siklus generatif pixel/difusi maupun ketergantungan penuh pada VLM screenshot**.

---

## 1. Mengapa JEPA (Bukan VLM Screenshot atau Model Generatif Pixel)?

Pendekatan VLM/difusi memaksa model memproses atau memprediksi dunia di **ruang pixel mentah**, yang memiliki dua kelemahan fundamental untuk *computer use*:
1. **Memboroskan kapasitas pada noise visual:** Wallpaper bergerak (`mpvpaper`/`awww`), anti-aliasing font, atau gradasi background tidak relevan bagi keputusan klik tombol.
2. **Tidak punya model transisi kausal eksplisit:** VLM hanya melihat frame $I_t$ dan menebak koordinat secara statis tanpa memprediksi representasi keadaan pasca-aksi secara terstruktur.

Sebaliknya, **JEPA** (seperti konsep I-JEPA / V-JEPA oleh Yann LeCun) bekerja di **ruang representasi laten abstrak ($s_t \in \mathbb{R}^d$)**:
- **Context Encoder $E_\theta(x_t)$:** Memetakan observasi layar saat ini $x_t$ (bukan PNG, melainkan kombinasi node USSG + raw linear byte patches) menjadi vektor/set-embedding laten $s_t$.
- **Predictor $P_\phi(s_t, a_t) \to \hat{s}_{t+1}$:** Memprediksi embedding keadaan layar *berikutnya* $\hat{s}_{t+1}$ jika aksi kandidat $a_t$ (mis. klik node `n_84a1`, tekan `Ctrl+L`, ketik teks) dieksekusi.
- **Target Encoder $E_{\bar{\theta}}(x_{t+1})$ (EMA / Stop-Gradient):** Meng-encode keadaan aktual $x_{t+1}$ pasca-aksi menjadi $s_{t+1}$, lalu menghitung jarak energi:
  $$\mathcal{E}(s_{t+1}, \hat{s}_{t+1}) = \| s_{t+1} - \hat{s}_{t+1} \|_2^2 \quad \text{(atau cosine distance)}$$

---

## 2. Arsitektur Dual-Branch Encoder untuk `subpixel-mcp`

Karena input kita adalah **hybrid** (metadata struktural + byte layar mentah), state encoder dirancang memiliki dua cabang yang disatukan ke ruang laten bersama:

```text
  ┌──────────────────────────┐        ┌──────────────────────────────┐
  │  USSG Structural Graph   │        │  Raw Linear Byte Patches     │
  │  (SwayIPC + AT-SPI2)     │        │  (Dirty 16x16 / 32x32 tiles) │
  └────────────┬─────────────┘        └──────────────┬───────────────┘
               │                                     │
               ▼                                     ▼
  ┌──────────────────────────┐        ┌──────────────────────────────┐
  │ Structural Token/Graph   │        │ Lightweight Patch Encoder    │
  │ Encoder (Role, Rect,     │        │ (Conv/ViT-Tiny / MLP-Mixer  │
  │ State, Text Embed)       │        │ langsung dari BGRA linear)   │
  └────────────┬─────────────┘        └──────────────┬───────────────┘
               │                                     │
               └──────────────┬──────────────────────┘
                              ▼
             ┌────────────────────────────────┐
             │ Cross-Modal Latent State (s_t) │
             │  - Global state summary vector │
             │  - Per-element latent tokens   │
             └────────────────┬───────────────┘
                              │
                              ▼
             ┌────────────────────────────────┐
             │ Action-Conditioned Predictor   │
             │ P_phi(s_t, a_t) -> s_hat_{t+1} │
             └────────────────────────────────┘
```

### Keunggulan Dual-Branch Ini:
1. **Jika elemen punya node AT-SPI2 jelas:** Cabang struktural mendominasi dengan representasi semantik yang eksak (`role=push_button`, `label="Save"`, `rect=[...]`).
2. **Jika elemen berada di area opaque (canvas, WebView, terminal, game):** Cabang *Raw Byte Patch* mengambil alih representasi spasial dari patch byte `BGRA` tanpa perlu konversi PNG atau OCR berat.
3. **Invariant terhadap tema/wallpaper:** Karena dilatih/disetel dengan contrastive/JEPA objective pada transisi UI, perubahan warna dekorasi atau wallpaper diabaikan dalam vektor laten inti.

---

## 3. Tiga Fungsi Utama JEPA dalam Loop Pengambilan Keputusan Agent

### 3.1 Candidate Action Scoring (Pre-Execution Rollout)
Ketika LLM/Agent MCP memiliki tujuan (mis. *"buka menu pengaturan jaringan"* atau *"submit form"*), `subpixel-mcp` tidak sekadar melempar daftar koordinat mentah, melainkan dapat menjalankan simulasi ringan:
- Diberikan daftar kandidat aksi $\{a^{(1)}, a^{(2)}, \dots, a^{(k)}\}$ pada node USSG/byte region,
- Predictor $P_\phi(s_t, a^{(i)})$ menghasilkan prediksi state $\hat{s}_{t+1}^{(i)}$,
- **Goal/Transition Scorer** memberi skor probabilitas keberhasilan, risiko destruktif (mis. menutup window, tombol "Delete"), dan estimasi *state gain* (apakah aksi ini memindahkan state ke arah tujuan atau hanya *no-op*).

### 3.2 Anomaly & Outcome Verification (Post-Execution Check)
Setelah aksi $a_t$ dieksekusi lewat input layer:
1. Tunggu event damage dari Wayland/PipeWire (dengan timeout adaptif, mis. `50ms–500ms`).
2. Ambil `ByteFrameDelta` + USSG baru → encode menjadi $s_{t+1}$.
3. Bandingkan $s_{t+1}$ dengan prediksi $\hat{s}_{t+1}$ dan $s_t$:
   - **`s_{t+1} ≈ s_t` (No-op):** Aksi tidak berefek (mis. klik meleset, elemen disabled, window tidak fokus). Agent langsung diberi sinyal `outcome: NO_EFFECT`.
   - **`E(s_{t+1}, s_hat_{t+1}) < threshold` (Expected Transition):** Transisi sesuai prediksi (mis. dialog terbuka, tab berpindah, fokus pindah).
   - **`E(s_{t+1}, s_hat_{t+1}) > threshold` (Unexpected Transition):** Muncul modal error, popup notifikasi `mako`, atau crash aplikasi. Agent mendapat diff terstruktur tentang apa yang berubah.

### 3.3 Compact Context Delivery ke LLM (Consumer Model)
Model AI eksternal (MCP client seperti Claude, Gemini, OpenCode, dll.) tidak pernah dibanjiri gambar mentah. Model menerima:
- Ringkasan USSG (node relevan + koordinat terverifikasi),
- Deskripsi perubahan delta sejak langkah terakhir,
- Skor/prediksi transisi dari modul JEPA (bila aktif),
- Opsi fallback: hanya jika region tertentu berstatus `ambiguous` dan *explicitly requested*, `subpixel-mcp` baru mengekstrak crop kecil region tersebut.

---

## 4. Realitas Compute & Strategi Deployment (`enigma` vs Offload)

Target host `enigma` menggunakan **Intel Celeron N4020 (2C/2T, tanpa AVX-512, GPU UHD 600 tanpa CUDA)**. Ini menuntut desain runtime inference yang realistis:

| Mode | Tempat Eksekusi JEPA | Target Latensi | Cocok Untuk |
|---|---|---|---|
| **Mode 0: Heuristic + Structural (Zero-ML Baseline)** | 100% lokal di CPU `enigma` (Rust murni) | `< 5 ms` | Validasi pipeline byte-delta + USSG + rule-based state transition sebelum model JEPA dilatih |
| **Mode 1: Tiny Quantized Edge JEPA (`ort` / `candle` INT8)** | Lokal di CPU / OpenVINO iGPU `enigma` (model < 15M params, patch embedding 16x16) | `15–50 ms` | Encoding patch lokal + deteksi anomaly/no-op real-time |
| **Mode 2: Split Edge-Client / Remote JEPA Worker** | Capture & USSG di `enigma` (Rust), vektor patch/graph dikirim via gRPC/HTTP lokal ke GPU server (`V-JEPA` / `I-JEPA` backbone) | `20–80 ms` (LAN) | Riset V-JEPA penuh, multi-step world-model rollout, dan training data collection |

---

## 5. Riset Terbuka untuk Dokumen 03

1. **Representasi Dataset Transisi UI `(x_t, a_t, x_{t+1})`:** Bagaimana merekam sesi penggunaan desktop nyata (byte patch delta + USSG snapshot + event `evdev`/Wayland) untuk melatih predictor JEPA tanpa membocorkan data sensitif?
2. **Patch Size & Token Budget:** Pada resolusi `1366x768`, apakah patch `16×16` (`4.128` patch) perlu di-pool ke *sparse active patches* (hanya patch di sekitar window fokus + dirty region) agar cukup ringan bagi encoder lokal?
3. **Interaksi V-JEPA dengan Temporal Window:** Berapa frame historis ($t-k \dots t$) yang dibutuhkan untuk membedakan animasi loading/spinner dengan layar statis?
