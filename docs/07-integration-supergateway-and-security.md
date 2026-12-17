# 07 — Panduan Integrasi (`stdio` & `supergateway`) serta Arsitektur Keamanan

Dokumen ini menjelaskan bagaimana `subpixel-mcp` dirancang untuk dihubungkan ke berbagai klien agen AI—mulai dari agen CLI/IDE lokal hingga klien web/remote menggunakan **`github.com/supercorp-ai/supergateway`**—beserta *threat model* dan batasan keamanan yang wajib dipatuhi.

> **Catatan Status:** Perintah dan konfigurasi di bawah menggambarkan **arsitektur target integrasi** berdasarkan spesifikasi transport `stdio` MCP dan perilaku terverifikasi `supergateway`. Implementasi binary `subpixel-mcp` sendiri mengikuti roadmap pada Dokumen 05.

---

## 1. Dua Pola Integrasi Utama

### 1.1 Pola A — Koneksi Lokal Langsung (`stdio`)
Cocok untuk agen yang berjalan langsung di host yang sama dengan sesi Wayland/SwayFX (misalnya **Antigravity CLI (`agy`)**, **OpenCode**, **Claude Code**, atau **Codex**):

```text
[ Agen CLI Lokal (mis. agy / opencode) ]
                 │  JSON-RPC 2.0 via stdin/stdout (stdio)
                 ▼
         [ subpixel-mcp ]
                 │
   ┌─────────────┼─────────────┬──────────────┐
   ▼             ▼             ▼              ▼
Wayland      swayipc       AT-SPI2      virtual-input /
screencopy                  (D-Bus)        /dev/uinput
```

**Keunggulan pola lokal:**
- Latensi terendah (tanpa overhead HTTP/jaringan).
- Mewarisi environment sesi user secara langsung (`WAYLAND_DISPLAY`, `SWAYSOCK`, `DBUS_SESSION_BUS_ADDRESS`, `XDG_RUNTIME_DIR`).
- Tidak membuka port jaringan apa pun.

---

### 1.2 Pola B — Koneksi Jaringan/Web via `supercorp-ai/supergateway`
Ketika Anda ingin mengakses `subpixel-mcp` dari host berbeda, kontainer terisolasi, atau klien web/remote (termasuk integrasi ke layanan seperti `gemini.google.com` apabila diakses melalui host/antarmuka klien yang mendukung MCP `Streamable HTTP` atau `SSE`), `supergateway` bertindak sebagai penerjemah transport:

```text
[ Klien Web / Remote Agent Host ]
        │  HTTPS + Auth (melalui Tunnel / Reverse Proxy Aman)
        ▼
[ supergateway ]  (--outputTransport streamableHttp atau sse)
        │  JSON-RPC 2.0 via stdio
        ▼
[ subpixel-mcp ]  (berjalan di dalam sesi user Sway/Wayland)
```

#### Mengapa `subpixel-mcp` Sangat Ideal untuk `supergateway`?
- **Transport yang didukung `supergateway`:** `supergateway` dapat membungkus proses `--stdio` lokal dan mengeksposnya via `--outputTransport streamableHttp` (default route `/mcp`, mendukung `--stateful` dan `--sessionTimeout`) maupun `--outputTransport sse` (default `--port 8000`).
- **Payload Ringan di Jalur HTTP/SSE:** Karena `subpixel-mcp` mengirimkan **USSG JSON + ringkasan delta byte**, lalu lintas jaringan tetap sangat kecil dan stabil dibanding MCP *computer use* konvensional yang mendorong gambar Base64 berukuran megabyte di setiap giliran percakapan.

#### Contoh Pola Peluncuran Konseptual (Target Fase 3+)
*(Diisi setelah binary `subpixel-mcp` tersedia; contoh di sini memakai pola flag resmi `supergateway`)*:

```bash
# Mode Streamable HTTP (direkomendasikan untuk transport jaringan MCP modern)
npx -y supergateway \
  --stdio "subpixel-mcp" \
  --outputTransport streamableHttp \
  --stateful \
  --port 8000

# Atau mode SSE jika klien remote hanya mendukung SSE
npx -y supergateway \
  --stdio "subpixel-mcp" \
  --outputTransport sse \
  --port 8000
```

> **Penting soal Environment Sesi:** Karena `subpixel-mcp` harus berbicara dengan compositor Wayland dan bus D-Bus AT-SPI2 milik user aktif, proses `supergateway` (atau wrapper-nya) **harus dijalankan di dalam sesi user desktop aktif** (atau sebagai *systemd user service* yang mewarisi `WAYLAND_DISPLAY`, `SWAYSOCK`, dan `DBUS_SESSION_BUS_ADDRESS`).

---

## 2. Catatan Kompatibilitas Klien Web & Remote

1. **Klien Native MCP (`agy`, `opencode`, dll.):** Sudah mendukung MCP secara langsung tanpa jembatan tambahan di mode lokal, dan bisa memakai `--streamableHttp` / `--sse` jika host `subpixel-mcp` berada di mesin terpisah.
2. **Integrasi dengan `gemini.google.com` atau Cloud Web UI:**
   - Web UI konsumen publik tidak selalu bisa menghubungi `localhost` secara langsung dan membutuhkan endpoint HTTPS publik/terotorisasi serta dukungan konektor MCP/tool-bridge di sisi host atau kliennya.
   - Jangan mengasumsikan `gemini.google.com` dapat langsung terhubung ke `http://127.0.0.1:8000` tanpa lapisan **tunnel aman + adaptor/konektor MCP** yang didukung oleh lingkungan klien tersebut.

---

## 3. Model Ancaman & Hardening Keamanan (*Wajib* untuk Mode Gateway)

Memberikan kendali GUI (*membaca layar + menggerakkan pointer/keyboard*) melalui jaringan adalah permukaan risiko tinggi (*Remote Interactive Control*). Komunitas yang mengadopsi pola `supergateway` wajib menerapkan lapisan pertahanan berikut:

### 3.1 Keamanan Transport & Jaringan
1. **Bind Loopback Saja (`127.0.0.1`):** Jangan pernah mengekspos port `supergateway` langsung ke `0.0.0.0` di jaringan publik tanpa reverse proxy.
2. **Tunnel Terautentikasi & Enkripsi TLS:** Gunakan salah satu jalur aman berikut di depan `supergateway`:
   - **Reverse Tunnel + Zero-Trust Access** (mis. Cloudflare Tunnel dengan Access Policy / Service Token), atau
   - **VPN / WireGuard / Tailscale** atau **SSH Port Forwarding** antar host tepercaya, atau
   - **Reverse Proxy (Caddy/Nginx)** dengan TLS + header autentikasi (`Authorization: Bearer ...`) sebelum meneruskan ke loopback port `8000`.
3. **Session Timeout Ketat:** Aktifkan `--sessionTimeout` di mode stateful agar sesi MCP yang menganggur otomatis kedaluwarsa.

### 3.2 Keamanan di Sisi `subpixel-mcp` (Host-Level Guardrails)
1. **Protected Windows / Redaction Policy:**
   - Daftar blokir otomatis berdasarkan `app_id` / `title` (mis. password manager, jendela `pinentry`, prompt `sudo` di terminal, `swaylock`, aplikasi perbankan).
   - Ketika window terproteksi aktif atau terdeteksi di atas region target, `subpixel-mcp` **menolak membaca byte buffer / AT-SPI2** dari area tersebut maupun menginjeksi input ke dalamnya.
2. **Emergency Hardware Kill-Switch:**
   - Binding shortcut khusus di level compositor (mis. `$mod+Escape` di Sway) yang mengirim `SIGUSR1` ke `subpixel-mcp` untuk memutus mode injeksi input secara instan (*read-only freeze*).
3. **Rate Limiting & Action Budget:**
   - Batasi jumlah klik/ketik per detik dan tolak urutan tombol sistem berbahaya (seperti shortcut shutdown/reboot atau modifikasi terminal root tanpa konfirmasi).
4. **Human-in-the-Loop Confirmation untuk Aksi Kritis:**
   - Untuk mode remote via `supergateway`, sediakan opsi *dry-run / preview* (`action_predict` tanpa eksekusi) atau konfirmasi notifikasi interaktif (`mako` / `rofi`) sebelum agen melakukan aksi berisiko tinggi (mis. klik tombol kirim email, transaksi, atau penghapusan data).

---

## 4. Ringkasan Checklist Sebelum Menjalankan di Produksi / Harian

- [ ] `subpixel-mcp` berjalan di sesi user aktif dengan `WAYLAND_DISPLAY` & `SWAYSOCK` valid.
- [ ] Daftar *Protected Windows* dan *Kill-Switch* Sway sudah dikonfigurasi.
- [ ] Untuk akses jarak jauh via `supergateway`, endpoint tersembunyi di balik TLS + autentikasi kuat (tidak terbuka polos di internet).
- [ ] Audit log JSONL aktif mencatat seluruh pemanggilan `input_pointer` dan `input_keyboard`.
