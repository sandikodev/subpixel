# Agentic Workflow Reference — `sandikodev` (`enigma`)

Panduan praktis menjalankan tim multi-agen *closed-loop* untuk membangun `subpixel-mcp` tanpa membuat CPU 2-core / RAM 7.6 GiB di `enigma` kewalahan.

---

## 1. Setup Lingkungan Build Terisolasi (Sekali di Awal)

Sesuai `BUILD_RULES.md`, siapkan container Distrobox khusus agar seluruh dependency `cargo` & `target/` tidak mengotori `/` atau `/home` host:

```bash
distrobox create --name subpixel-dev --image archlinux:latest
distrobox enter subpixel-dev -- sudo pacman -Syu --needed rust wayland pipewire libxkbcommon libdrm mesa pkgconf
```

---

## 2. Pembagian Eksekusi Paralel vs Serial

| Jenis Pekerjaan | Paralelisme | Lingkungan |
|---|---|---|
| Desain, coding modul terpisah, review, penulisan unit test | **Bebas paralel (10–20+ agen)** | Worktree / branch terisolasi (cloud reasoning) |
| `cargo check` / `cargo clippy` / `cargo test` | **1 antrean serial (`build-queue-runner`)** | `distrobox enter subpixel-dev` |
| Pengujian GUI klik/ketik & pengukuran FPS/latency | **1 antrean serial (`headless-gui-e2e-agent`)** | `WLR_BACKENDS=headless sway` terisolasi |
| Training dataset UI-JEPA (Fase 4) | **Offload** | Mesin GPU eksternal / batch offline |

---

## 3. Protokol Handshake Tiap Iterasi (Closed-Loop)

1. Worker agen di squad B/C/D menyelesaikan perubahan pada branch/worktree masing-masing.
2. `pal-boundary-auditor` memverifikasi tidak ada kebocoran OS/FFI ke `subpixel-core`.
3. `build-queue-runner` mengeksekusi compile & unit test; jika gagal, error persis dikembalikan ke worker terkait.
4. Untuk perubahan capture/grounding/input, `headless-gui-e2e-agent` + `perf-benchmark-agent` + `security-redteam-agent` menjalankan skenario Gate aktif dan mencatat hasilnya ke `evaluation-tracker.md`.
5. Setelah semua cek Gate hijau, `architect-coordinator` melakukan merge ke `main`.
