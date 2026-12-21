# 11 — Tinjauan Kritis Ilmiah & Pivot ke Arsitektur *Tiered Hybrid Router*

> **Tanggal Arsip:** 21 Desember 2026 (`+0700` / WIB)  
> **Pemicu:** Uji realitas di desktop pengguna (skenario inspeksi produk Shopee + kategorisasi bookmark Chrome), audit metakognitif kode oleh dua subagent pengkritik independen (*Architecture Skeptic* & *OS/Semantics Pragmatist*), serta sintesis literatur riset *computer use* 2025–2026.

Dokumen ini mengarsipkan **kritik jujur** terhadap asumsi awal `subpixel` (*"zero-screenshot, byte-first heuristics + JEPA"*), bukti temuan langsung di kode **`main@ebecc00`**, perbandingan dengan paper saintifik terkini, serta **arah arsitektur baru yang lebih efektif, efisien, dan bersih**.

---

## 1. Mengapa Evaluasi Kritis Ini Dilakukan?

Pada pengujian langsung di sesi SwayFX `0.5.3` (`wayland-1`, 21 Desember 2026), `subpixel-mcp` melaporkan:
- `capability_level`: **`Full`** (`wlr-screencopy(wl_shm)` + `swayipc` `scale=0.875` + `at-spi2(zbus)` + `wlr-virtual-pointer+keyboard`), `logical_bounds: 1561×877`.
- `last_capture_ms`: **`93.81 ms`**, `last_grounding_ms`: **`33.32 ms`**.
- `screen_observe(scope="all")` mengembalikan **`9` node**, **seluruhnya** `source: "byte_segment"`, `role: "visual_region"`, dan **`label: null`** (**`0` node semantik AT-SPI2**).

Dari uji nyata tersebut terungkap batas mendasar: untuk tugas yang menuntut **membaca teks, membandingkan isi, dan mengurutkan elemen** (seperti halaman marketplace Shopee), persepsi *"kotak kontras byte tanpa OCR"* maupun AT-SPI2 dangkal tidak cukup.

---

## 2. Sintesis Literatur Riset Saintifik (2025–2026)

| Paper / Sistem | Temuan Kunci | Implikasi Langsung bagi `subpixel` |
|---|---|---|
| **OSWorld & OSWorld-Verified** (2024–2025) | *Accessibility tree* unggul jauh dalam latensi, biaya token, dan presisi struktural pada aplikasi yang API-nya rapi. *Screenshot* unggul dalam generalitas (`<canvas>`, game, app tanpa a11y). Konsensus: **hybrid** mengalahkan keduanya secara tunggal. | Jangan buang *semantic tree* maupun *visual fallback*; kombinasikan berdasarkan ketersediaan sinyal terbaik. |
| **UFO2: The Desktop AgentOS** (Microsoft Research, 2025–2026) | Menyatukan kanal aksi **Native API / UIA dulu**, lalu fallback ke **learned visual parser (`OmniParser V2`)** + *speculative multi-action planning* + virtual desktop PiP. Laporan benchmark *Hybrid Computer Use (HCU)* pada OSWorld 2.0 mencatat **17%–30% lebih sedikit langkah & biaya** dibanding loop screenshot murni. | Mengonfirmasi bahwa **hirarki API/DOM/A11y → Visual** adalah arsitektur desktop agent yang paling efisien. |
| **GUI-JEPA** (*Candidate-Conditioned JEPA Latents as a Fast Action Policy for Mobile GUI Agents*, Okt 2026 — SJTU / NTU / Alibaba Cloud) | Mencapai **2.8×–4.0× speedup** vs `Qwen2.5-VL-7B`, **86%–92%** akurasi *in-distribution*, hanya dengan **6% parameter** pada *AndroidControl*. **Catatan krusial:** tetap menggunakan **encoder visual JEPA terlatih pada screenshot GUI**, bukan heuristik kontras/grid manual; dan *randomly initialized predictor* setara dengan predictor yang dipretrain pada dinamika layar. | Klaim JEPA hanya sah bila menggunakan **representation encoder & scoring head terlatih**. Nilai utamanya ada pada **encoder + action scoring**, bukan prediksi delta byte mentah. |
| **GUI-Actor** (Microsoft Research, NeurIPS 2025) | *Coordinate-free visual grounding*: attention head `<ACTOR>` langsung memilih patch visual tanpa men-decode angka `(x, y)` sebagai teks; melampaui model jauh lebih besar pada *ScreenSpot-Pro*. | Pendekatan modern menyelesaikan masalah "salah tebak pixel" lewat **grounding berbasis patch/attention**, bukan semata dengan menghapus visi. |
| **ShowUI** (CVPR / 2024–2026) | *UI-guided token selection* memangkas **~33%** visual token statis yang redundan. | Intuisi efisiensi `subpixel` (membuang region statis) **valid secara ilmiah**, tetapi seharusnya diwujudkan sebagai **filter/trigger ROI** untuk encoder/OCR/VLM, bukan pengganti semantik. |
| **OmniParser V2** (2025), **UI-TARS / 1.5 / 2**, **OpenCUA** (NeurIPS 2025, `45.0%` OSWorld-Verified), **Ferret-UI Lite** (Apple, Sep 2025) | Seluruh baseline terkuat mengandalkan **model visual terlatih** (termasuk varian kecil on-device 3B), bukan threshold gradien piksel manual. | Untuk `<canvas>`, game, atau aplikasi tanpa a11y, *cropped-ROI OCR / small trained parser* jauh lebih andal daripada edge heuristic. |
| **WebDreamer** (TMLR 2025) & **MobileDreamer** (Okt 2026) | *Lookahead planning* dilakukan di atas **sketsa semantik/spasial**, bukan matematika raw framebuffer. | Evaluasi *state transition* lebih bermakna di level graf/teks + sinyal perubahan visual. |

---

## 3. Audit Teknis Kode `subpixel` (`main@ebecc00`)

Dua audit independen (*Architecture Skeptic* dan *OS/Semantics Pragmatist*) mengidentifikasi temuan konkret berikut:

### 3.1 `subpixel-core`
1. **Padding byte tak terdefinisi di `delta.rs`:** `TileHasher` meng-hash seluruh 4 byte/piksel termasuk byte `X` yang bisa berisi sampah acak pada `Bgrx8` / `Rgbx8`, sehingga memicu *false dirty tiles*. Selain itu, scroll 1px menginvalidasi seluruh viewport dan HiDPI 2×–3× melipatgandakan jumlah tile 4×–9×.
2. **Tautologi cross-validation & blind spot `2px` di `segment.rs`:** Langkah sampling `2px` (`x += 2; y += 2`) melewati border `1px`; threshold `grad >= 22` buta pada tema gelap/flat dan menggabungkan teks web padat menjadi blob tanpa label (`label: None`). Di `region_edge_score`, satu piksel terang dapat menaikkan `non_uniform_ratio` hingga mempromosikan kotak kosong menjadi `hybrid(semantic+byte)` (`0.98`).
3. **Bias terbalik & label berlebihan di `jepa.rs`:** Implementasi saat ini adalah **scorer heuristik deterministik 32-dimensi** (grid `4×4` + 8 rasio + 8 strip), **bukan JEPA terlatih**. `predict_next_latent` mengabaikan `action.kind` dan `target_uid` dan menormalkan L2 setelah menambah konstanta — akibatnya **`predicted_state_gain` bias ke kuadran kosong/jarang**, sementara `<= 16` tile berubah langsung divonis `NoEffect`.
4. **UID tidak stabil & suppression agresif di `ussg.rs`:** Format `b_{idx:03}_{hash}` bergeser tiap ada kotak baru sehingga merusak `diff_ussg`; `already_covered` menghapus tombol bersarang hanya karena overlap `1px`; `find_occluding_surface` mengabaikan z-order asli sehingga notifikasi *click-through* ikut dianggap menutupi elemen.

### 3.2 `subpixel-backend-unix`
1. **`atspi_tree.rs` terlalu dangkal & mahal per node:** Dibatasi `MAX_AST_NODES = 48`, `MAX_AST_DEPTH = 7`, `MAX_QUERY_BUDGET_MS = 18`, `.take(24)`; membuat **2 `zbus::Proxy` baru per node**; belum membaca interface **`org.a11y.atspi.Text` / `Value` / `Action`**; mengabaikan `org.a11y.Status.IsEnabled`; memakai `GetLocalizedRoleName` yang bergantung locale; memakai `GetExtents(0u32)` yang rawan di Wayland; serta fallback `/run/user/1000/bus` hardcoded.
2. **`wayland_probe.rs` & `probe.rs` boros alokasi & ada bug tier:** Membuat/mmap/menghapus file shm setiap frame + double-copy ke `Vec<u8>`, memakai `frame.copy` (belum `copy_with_damage`), menyembunyikan kursor (`capture_output(0, ...)`), menjalankan capture awal yang dibuang di `probe.rs`, mematok `display_scale = 1.0` di luar Sway/Hyprland, dan bug `CapabilityLevel` di mana `(None, Some(_))` jatuh ke `MinimalByteOnly`.
3. **`wayland_input.rs` kaku untuk keyboard nyata:** Keymap US hardcoded membuang seluruh karakter non-ASCII secara diam-diam pada `TypeText` dan melakukan `queue.roundtrip()` sinkron di setiap event.

---

## 4. Arsitektur Baru: *Tiered Hybrid Router*

Alih-alih memaksa persepsi utama selalu berasal dari heuristik byte mentah, **pendekatan paling bersih, efisien, dan terbukti secara ilmiah** adalah **memilih kanal dengan rasio sinyal-terhadap-biaya tertinggi**:

```text
Tier 0 — App Native API / CLI / IPC           (paling murah, deterministik, 0 visual)
   ▼ (jika tidak tersedia)
Tier 1 — Browser Bridge (CDP / Extension)     (khusus web: marketplace, SaaS, DOM eksak, sesi asli)
   ▼ (jika non-browser)
Tier 2 — OS Accessibility Lengkap             (AT-SPI2 Text+Value+RoleName / UIA / AXUIElement)
   ▼ (jika a11y kosong / canvas / game)
Tier 3 — Dirty-Rect Trigger + Cropped ROI     (byte-delta memfd copy_with_damage memicu OCR lokal /
                                               small parser / GUI-JEPA hanya pada area yang berubah!)
```

### Posisi Jujur `subpixel` Setelah Pivot
- **Nilai sejati `subpixel`:** bukan *"0 screenshot di semua situasi"*, melainkan **0 *full-screen polling*** — menyediakan *dirty-rect / change-settle gate* super ringan, injeksi input OS deterministik lintas platform (PAL pure Rust), dan router persepsi bertingkat.
- **Prioritas Rekayasa Bertahap (Sebelum Ekspansi Redox OS / Neural Training):**
  1. Perbaiki kebenaran bug fondasi `subpixel-core` (`delta.rs` X-padding mask, `segment.rs` border/score fix, `ussg.rs` spatial UID + nested overlap, `jepa.rs` dokumentasi jujur sebagai heuristic baseline + perbaikan bias/verdict).
  2. Perbaiki efisiensi & kebenaran `subpixel-backend-unix` (`probe.rs` `CapabilityLevel`, `wayland_probe.rs` reusable shm pool, `atspi_tree.rs` `GetRoleName` + `Text`/`Value` + `IsEnabled` + budget adaptif browser + non-hardcoded runtime dir, `wayland_input.rs` hapus per-event roundtrip & log/fallback non-ASCII).
  3. Tambahkan adapter **Tier 1 (Browser CDP/DOM)** opsional berdampingan dengan `subpixel-mcp` untuk alur kerja web kompleks (e.g., Shopee/Seller Center/Ads Manager).
  4. Lanjutkan riset **GUI-JEPA** terlatih (encoder + scoring head) setelah korpus `TransitionRecord` nyata terkumpul, lalu backend `PipeWire`+`libei`/`reis` → `X11` → `Windows` → `macOS` → `Redox OS`.

---

## 5. Daftar Referensi

- *OSWorld / OSWorld-Verified* — Multimodal Desktop Agent Benchmarks
- *UFO2: The Desktop AgentOS* — Microsoft Research (2025–2026)
- *GUI-JEPA: Candidate-Conditioned JEPA Latents as a Fast Action Policy for Mobile GUI Agents* — SJTU / NTU / Alibaba Cloud (Okt 2026)
- *GUI-Actor: Coordinate-Free Visual Grounding for GUI Agents* — Microsoft Research (NeurIPS 2025)
- *OmniParser / OmniParser V2* — Microsoft Research (2024–2025)
- *UI-TARS / UI-TARS-1.5 / 2* — ByteDance (2025–2026)
- *OpenCUA: Open Foundations for Computer-Use Agents* — HKU / Salesforce / XLang (NeurIPS 2025)
- *ShowUI: One Vision-Language-Action Model for GUI Visual Agent* (CVPR / 2024–2026)
- *Ferret-UI Lite: Lessons from Building Small On-Device GUI Agents* — Apple (Sep 2025)
- *WebDreamer* (TMLR 2025) & *MobileDreamer* (Okt 2026)
