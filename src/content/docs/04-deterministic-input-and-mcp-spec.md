---
title: "04 — Input Deterministik & Spesifikasi MCP"
description: "Trait InputSink lintas OS, daftar tool & resource MCP, loop verifikasi, dan guardrails."
section: "architecture"
order: 4
badge: "Layer 4"
---

Agar siklus *observe → structure → predict → act → verify* tertutup sempurna, aksi dari agent harus dieksekusi di layer input bawah-layar melalui trait lintas-platform **`InputSink`** dengan akurasi sub-pixel/logical-pixel yang identik dengan peta koordinat Dokumen 02.

---

## 1. Jalur Injeksi Input Lintas OS (`InputSink` Trait)

| Target Platform | Implementasi `InputSink` |
|---|---|
| **Linux (Wayland `wlroots`)** | `zwlr_virtual_pointer_manager_v1` + `zwp_virtual_keyboard_manager_v1` |
| **Unix (Wayland GNOME/KDE/Umum)** | **`libei` / `reis`** (`liboeffis` / `ashpd` `org.freedesktop.portal.RemoteDesktop` → `ConnectToEIS`) atau fallback `/dev/uinput` (khusus Linux) |
| **Unix (X11 — Linux & BSD)** | `XTest` extension (`XTestFakeMotionEvent`, `XTestFakeKeyEvent`) |
| **Windows (10/11)** | Win32 `SendInput` (terkalibrasi DPI & koordinat virtual desktop) |
| **macOS** | CoreGraphics `CGEventPost` |
| **Redox OS** | Event injection ke multiplexer **`inputd`** / scheme **`orbital:`** |

### Detail Implementasi Jalur Linux/Wayland (Referensi Awal)

### 1.1 Jalur A — Wayland Compositor Virtual Input (Prioritas Utama di SwayFX)
Menggunakan dua protokol `wlroots`:
- **`zwlr_virtual_pointer_manager_v1`**
  - Mendukung `motion_absolute(time, x, y, x_extent, y_extent)`: compositor langsung memetakan koordinat absolut dalam ruang output (`0..1366`, `0..768`) tanpa perlu menerjemahkan ke range raw kernel `0..32767` atau mengkhawatirkan akselerasi mouse `libinput`.
  - Mendukung `button`, `axis` (scroll presisi), dan `frame`.
- **`zwp_virtual_keyboard_manager_v1`**
  - Mengirim keymap XKB secara langsung ke compositor, lalu mengirimkan keycode + modifier (`Shift`, `Ctrl`, `Alt`, `Super`) dan mendukung injeksi layout/karakter yang konsisten dengan konfigurasi keyboard Sway.
- **Kelebihan:** Tidak butuh daemon eksternal atau izin root `/dev/uinput`, terisolasi ke sesi Wayland aktif, dan memiliki sinkronisasi koordinat 1:1 dengan `swayipc` & `screencopy`.

### 1.2 Jalur B — Kernel-Level `/dev/uinput` (`evdev` crate di Rust)
Di `enigma`, `/dev/uinput` (`crw-rw---- root:input`) sudah dapat diakses oleh user `dev` (anggota grup `input`), dan `ydotoold` juga terpasang sebagai referensi pola.
- **Kapan digunakan:**
  - Sebagai *fallback* pada compositor yang tidak mendukung `wlr-virtual-pointer` (mis. GNOME/Mutter murni tanpa ekstensi), atau
  - Untuk skenario yang membutuhkan simulasi device fisik level kernel (termasuk virtual touchscreen `EV_ABS` dengan `ABS_X`/`ABS_Y` atau key combo yang ditangani sebelum compositor).
- **Catatan kalibrasi:** Jika memakai `EV_ABS` pada virtual pointer `uinput`, harus dibuat device terpisah dengan `INPUT_PROP_DIRECT` serta rentang min/max sesuai bounding box virtual seluruh output agar `libinput` tidak menerapkan kurva akselerasi relatif.

---

## 2. Spesifikasi MCP (`subpixel-mcp`)

Server berkomunikasi melalui **JSON-RPC 2.0** standar MCP (`stdio` untuk integrasi langsung dengan CLI/IDE seperti `agy`, `opencode`, `claude`, `codex`, atau `Streamable HTTP/SSE` untuk daemon persisten).

### 2.1 Daftar MCP Tools Inti

| Tool Name | Input Utama | Output & Perilaku |
|---|---|---|
| `screen_observe` | `{ scope: "focused" \| "all", include_byte_boxes: bool, max_nodes: usize }` | Mengembalikan **USSG** ringkas saat ini (output, active window, overlays, nodes terverifikasi) tanpa gambar. |
| `screen_get_delta` | `{ since_seq: u64, wait_ms?: u64 }` | Menunggu atau mengambil `ByteFrameDelta` + diff node USSG sejak `since_seq`. Sangat hemat token. |
| `screen_query` | `{ role?, text_contains?, region?, near_point? }` | Mencari node dengan skor confidence tertinggi; mengembalikan `uid`, `rect`, `center`, dan state. |
| `screen_inspect_patch` | `{ rect: [x,y,w,h], mode: "stats" \| "edges" \| "raw_sample" }` | Inspeksi mendalam byte buffer lokal di area spesifik (histogram warna, deteksi teks/garis, status animasi/loading). |
| `action_predict` | `{ candidate_actions: ActionSpec[], goal_hint?: string }` | *(Tahap JEPA)* Menjalankan predictor $P_\phi(s_t, a_t)$ untuk mengurutkan aksi kandidat berdasarkan energi prediksi dan risiko. |
| `input_pointer` | `{ kind: "move" \| "click" \| "double_click" \| "drag" \| "scroll", x: i32, y: i32, button?, verify?: bool }` | Eksekusi pointer deterministik. Jika `verify: true`, otomatis menunggu delta pasca-aksi dan mengembalikan ringkasan perubahan state. |
| `input_keyboard` | `{ kind: "type" \| "key" \| "combo", text?, keys?, delay_ms?, verify?: bool }` | Eksekusi keyboard via `virtual-keyboard` / `uinput` beserta verifikasi delta/fokus. |
| `screen_wait_change` | `{ region?: Rect, timeout_ms: u64, min_changed_tiles?: usize }` | Memblokir secara async hingga ada perubahan byte nyata di region target (menggantikan `sleep` buta!). |

### 2.2 MCP Resources & Subscriptions
- `subpixel://scene/current` — snapshot USSG terbaru.
- `subpixel://windows/tree` — hierarki window aktif + overlay.
- `subpixel://telemetry/capabilities` — `CapabilityManifest` hasil *runtime auto-probe* (`Full` / `VisualAndWindow` / `MinimalByteOnly`, backend aktif per axis, `CoordinateSpace`, serta alasan penolakan non-fatal di `probe_report`).
- `subpixel://telemetry/metrics` — latensi capture (ms), jumlah dirty tiles/detik, status backend aktif.

---

## 3. Loop Eksekusi Deterministik dengan Verifikasi Otomatis

```text
Agent memanggil input_pointer(click, x=660, y=438, verify=true)
   │
   ├─► 1. Pre-check: Apakah (660, 438) tertutup overlay (mako/rofi) atau window lain?
   │      Jika YA → tolak & kembalikan info blocker!
   │
   ├─► 2. Snapshot pre-state s_t (byte hash di sekitar target + fokus AT-SPI2)
   │
   ├─► 3. Kirim event pointer ke Wayland compositor (motion_absolute + button press/release)
   │
   ├─► 4. Tunggu frame damage / AT-SPI2 event (timeout mis. 250ms)
   │
   └─► 5. Evaluasi post-state s_{t+1}:
          - Hitung dirty_tiles & diff USSG
          - (Opsional) Hitung JEPA prediction error E(s_{t+1}, s_hat_{t+1})
          - Kembalikan hasil terstruktur: { status: "state_changed" | "no_effect" | "occluded", diff: ... }
```

---

## 4. Keamanan, Isolasi & Guardrails

Memberi agent kendali input di workstation utama (`enigma`) membawa risiko operasional yang harus ditangani di arsitektur MCP:
1. **Emergency Kill-Switch:** Binding key khusus di Sway (atau signal `SIGUSR1`) untuk membekukan seluruh injeksi input secara instan tanpa menghentikan observasi.
2. **Protected Surfaces / Windows:** Daftar `app_id` / `title` yang diblokir dari injeksi input otomatis (mis. password manager, terminal root/sudo prompt, atau `swaylock`).
3. **Action Rate-Limiting & Bounds Clamping:** Koordinat di luar output aktif ditolak; kecepatan klik/ketik dibatasi agar tidak membanjiri event queue Wayland.
4. **Audit Log Terstruktur:** Setiap aksi (`timestamp`, `uid`, `rect`, `pre_hash`, `post_hash`) dicatat ke JSONL lokal untuk debugging dan dataset riset JEPA.
