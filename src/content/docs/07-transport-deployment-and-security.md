---
title: "07 — Transport, Deployment & Keamanan"
description: "Transport stdio dan Streamable HTTP, threat model, Protected Windows, dan hardware kill-switch."
section: "ecosystem"
order: 7
badge: "Security"
---

Dokumen ini membahas bagaimana `subpixel-mcp` mengekspos kemampuannya ke klien agen AI melalui **transport standar Model Context Protocol (MCP)**—baik secara lokal maupun remote—tanpa bergantung pada alat eksternal tertentu, sekaligus memetakan *threat model* dan lapisan pengamanan host.

> **Prinsip Desain:** `subpixel-mcp` adalah server MCP mandiri berbahasa Rust. Transport jaringan (seperti *Streamable HTTP* / *SSE*) dibangun secara *transport-agnostic* di level spesifikasi MCP sehingga tidak terikat pada satu gateway atau klien tertentu.

---

## 1. Model Transport Native `subpixel-mcp`

Mengacu pada spesifikasi MCP (`rmcp` SDK di Rust), `subpixel-mcp` memisahkan **core engine** (capture byte-delta, USSG, JEPA, input injection) dari **transport adapter**:

### 1.1 Transport Lokal (`stdio`) — Jalur Primer
Cocok untuk agen yang berjalan langsung di workstation yang sama (misalnya **Antigravity CLI (`agy`)**, **OpenCode**, **Claude Code**, atau **Codex**):

```text
[ Agen CLI / IDE Lokal ]
          │  JSON-RPC 2.0 via stdin/stdout (stdio)
          ▼
   [ subpixel-mcp ]  (berjalan di sesi Wayland user aktif)
```

- **Latensi terendah:** Nol overhead jaringan maupun serialisasi HTTP.
- **Konteks sesi langsung:** Mewarisi `WAYLAND_DISPLAY`, `SWAYSOCK`, dan `DBUS_SESSION_BUS_ADDRESS` secara otomatis.
- **Permukaan serangan minimal:** Tidak ada socket TCP/HTTP yang terbuka.

### 1.2 Transport Jaringan (`Streamable HTTP` / `SSE`) — Opsional untuk Remote & Multi-Client
Untuk kebutuhan agen yang berjalan di kontainer terpisah, host lain, atau antarmuka web yang mendukung konektor MCP jarak jauh:

```text
[ Klien Agen Remote / Kontainer ]
          │  HTTPS + Auth (Loopback Reverse Proxy / Tunnel)
          ▼
   [ subpixel-mcp ]  (--transport streamable-http / native rmcp)
       atau
   [ Bridge Eksternal Opsional ]  (mis. supergateway / MCP proxy: stdio ↔ HTTP)
```

- **Native First:** Implementasi target via `rmcp` mendukung mode *Streamable HTTP* langsung di dalam binary Rust sehingga tidak mewajibkan runtime Node.js/bridge tambahan.
- **Bridge Eksternal sebagai Opsi:** Jika hanya mode `stdio` yang dipakai sementara klien butuh HTTP/SSE, adapter eksternal seperti `supercorp-ai/supergateway` atau reverse proxy MCP lain dapat dipakai secara opsional—tanpa menjadi dependensi arsitektur inti.
- **Efisiensi Payload:** Karena yang dikirim hanyalah **USSG JSON + diff byte-tile**, trafik jaringan tetap dalam orde kilobyte per langkah (berbeda jauh dari MCP screenshot yang memindahkan megabyte Base64 PNG).

> **Syarat Environment Sesi:** Baik dijalankan langsung maupun sebagai service user (`systemd --user`), `subpixel-mcp` wajib berjalan di dalam sesi desktop aktif agar memiliki akses sah ke Wayland socket, Sway IPC, dan bus D-Bus AT-SPI2.

---

## 2. Arsitektur Keamanan & Guardrails Host

Memberikan agen kendali GUI (*membaca byte layar + menginjeksi input pointer/keyboard*) menuntut pertahanan berlapis di dalam **`subpixel-mcp` itu sendiri**, terlepas dari transport apa yang dipakai:

### 2.1 Guardrails Inti (Berlaku di Semua Transport, Lokal maupun Remote)
1. **Protected Windows & Redaction Policy:**
   - Daftar blokir otomatis berdasarkan `app_id` / `title` / class (mis. password manager, `pinentry`, prompt autentikasi `sudo`, `swaylock`, aplikasi finansial).
   - Ketika window terproteksi fokus atau menutupi koordinat target, `subpixel-mcp` menolak membaca byte buffer / AT-SPI2 area tersebut dan memblokir seluruh injeksi input.
2. **Emergency Hardware Kill-Switch:**
   - Shortcut level compositor (mis. `$mod+Escape` di Sway) yang mengirim sinyal (`SIGUSR1`) untuk membekukan mode injeksi input seketika (*read-only freeze*).
3. **Bounds Clamping & Rate Limiting:**
   - Koordinat di luar output aktif ditolak; laju klik dan pengetikan dibatasi agar agen yang mengalami *loop* tidak membanjiri antrean event compositor.
4. **Audit Log Terstruktur:**
   - Setiap pemanggilan `input_pointer` dan `input_keyboard` dicatat secara lokal (`timestamp`, target `uid`, `rect`, `pre_hash`, `post_hash`) untuk audit dan reproduksi bug.

### 2.2 Pengamanan Tambahan Saat Diekspos ke Jaringan (Mode Remote)
1. **Bind Loopback Saja (`127.0.0.1`):** Endpoint HTTP MCP tidak boleh di-bind langsung ke `0.0.0.0` di jaringan publik.
2. **TLS + Autentikasi Ketat:** Selalu tempatkan di belakang reverse tunnel/proxy terenkripsi dengan verifikasi identitas (mis. mTLS, Bearer Token, WireGuard/Tailscale, SSH tunnel, atau Zero-Trust Access).
3. **Session Timeout & Least Privilege:** Batasi umur sesi stateful dan sediakan mode *read-only observation* (`screen_observe` / `screen_get_delta` saja) atau konfirmasi interaktif (`mako` / `rofi`) sebelum aksi berisiko tinggi dieksekusi.

---

## 3. Checklist Kesiapan Deployment

- [ ] `subpixel-mcp` berjalan di sesi user desktop dengan `WAYLAND_DISPLAY` & `SWAYSOCK` valid.
- [ ] Daftar *Protected Windows* dan *Kill-Switch* sudah aktif di konfigurasi lokal.
- [ ] Jika mode jaringan diaktifkan, server hanya listen di loopback (`127.0.0.1`) di balik TLS + autentikasi.
- [ ] Audit log lokal aktif memantau setiap aksi input.
