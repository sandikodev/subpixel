# OpenKB Decision Log (`subpixel-mcp`)

Catatan keputusan arsitektur inti agar agen dan kontributor tidak mengulang perdebatan yang sudah selesai:

### ADR-001 — Memilih Rust sebagai Bahasa Utama
- **Keputusan:** Memprioritaskan Rust dibanding Zig untuk implementasi utama.
- **Alasan:** Ekosistem matang untuk `rmcp`, `wayland-client`, `pipewire-rs`, `x11rb`, `zbus`/`atspi`, `windows-rs`, `AccessKit`, `ort`/`candle`, dan keselarasan target native `x86_64-unknown-redox`.

### ADR-002 — Zero-Screenshot & JEPA-Guided Decision
- **Keputusan:** Tidak mengandalkan screenshot PNG penuh + tebakan koordinat VLM. Menggunakan `ByteFrameDelta` + USSG + JEPA *latent transition model*.
- **Konsekuensi:** Agen teks non-multimodal tetap dapat mengoperasikan GUI dengan presisi koordinat dan payload ukuran kilobyte.

### ADR-003 — Platform Abstraction Layer (PAL) & Zero-Config Auto-Probe
- **Keputusan:** Memisahkan `subpixel-core` (*pure Rust*, nol C FFI) dari backend Unix (`#[cfg(unix)]` bersama Linux/*BSD), Windows, macOS, dan Redox OS dengan deteksi kemampuan otomatis saat startup + *graceful degradation*.
- **Alasan:** Menghindari ledakan matriks `OS × Distro × Init × DM × DE × WM` dan menghilangkan konfigurasi deklaratif manual dari pengguna.

### ADR-004 — Transport-Agnostic & Core Engine vs MCP Decoupling
- **Keputusan:** Memposisikan `subpixel-core` + `subpixel-jepa` sebagai engine mandiri, sementara `subpixel-mcp` hanyalah salah satu adapter harness (tanpa mengikat diri ke gateway eksternal tertentu dan terbuka untuk adapter CLI/Daemon/SDK).

### ADR-005 — OpenKB (`SHARED/` di `main` + `openkb/<username>` Orphan Branch)
- **Keputusan:** Menyimpan standar evaluasi dan topologi agen bersama di `.openkb/SHARED/`, sementara catatan dan variasi alur kerja masing-masing kontributor diisolasi di `.openkb/PERSONAL/` (gitignored) atau orphan branch `openkb/<username>`.
