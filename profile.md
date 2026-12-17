# OpenKB Profile — `sandikodev`

- **Maintainer:** `@sandikodev`
- **Primary Workstation (`enigma`):**
  - **OS / Kernel:** Arch Linux (`7.2.9-zen1-1-zen`)
  - **Compositor:** SwayFX `0.5.3` (`wlroots-0.19`, Wayland)
  - **CPU / GPU:** Intel Celeron N4020 (2C/2T, 800–2800 MHz) / Intel UHD Graphics 600 (Gemini Lake, `i915`)
  - **RAM / Swap:** 7.6 GiB RAM + 4 GiB zram (`pri=100`) + 8.5 GiB disk swap (`pri=10`)
  - **Subsistem Terverifikasi:** `/dev/dri/renderD128` (`libdrm`, `gbm`), `xdg-desktop-portal-wlr` + `libpipewire-0.3`, `at-spi2-registryd`, `/dev/uinput`
- **Preferred Agent Harnesses:** Antigravity CLI (`agy`), `opencode`, `claude`, `codex`
- **Build Discipline (`BUILD_RULES.md`):** Kompilasi Rust berulang (`cargo build`) diisolasi ke **Distrobox (`podman`)** agar host tetap bersih dan build cache terkendali.
- **Prinsip Pengujian:** Uji GUI *closed-loop* wajib dijalankan pada *nested/headless* Sway (`WLR_BACKENDS=headless`), bukan langsung di sesi kerja utama kecuali pada tahap validasi akhir yang terawasi.
