---
title: "Blueprint Tim Agentic Closed-Loop"
description: "Topologi 21+ peran agen dalam 5 Squad dengan build-queue lock & headless display lock."
section: "openkb"
order: 12
badge: "OpenKB"
---

Dokumen ini mendefinisikan **peran pekerja agentic**, **aturan isolasi hardware**, dan **siklus feedback *closed-loop*** untuk membangun serta memverifikasi proyek ini secara otonom maupun semi-otonom.

> **Fleksibilitas Komunitas:** Ini adalah arsitektur acuan (`baseline`). Setiap kontributor atau tim bebas memodifikasi komposisi agennya di `.openkb/PERSONAL/` atau orphan branch `openkb/<username>`.

---

## 1. Aturan Kritis Isolasi Resource Lokal (Wajib untuk Edge Host seperti `enigma`)

Banyak agen LLM dapat bekerja paralel menulis kode di cloud, **tetapi eksekusi lokal di host berdaya rendah (mis. 2C/2T, 7.6 GiB RAM) harus mematuhi dua kunci serialisasi**:

1. **Single Build-Queue Lock (`build-queue-runner`):**
   - Jangan pernah menjalankan `cargo build` / `cargo test` secara paralel dari banyak worker sekaligus di host 2 core (risiko CPU thrashing & OOM).
   - Semua worker menulis kode pada worktree/branch terpisah, lalu mengirimkan permintaan compile/test ke **1 antrean build** (idealnya di container Distrobox sesuai `BUILD_RULES.md`, atau di-offload ke build server remote).
2. **Single Display-Test Lock (`headless-gui-e2e-agent`):**
   - Pengujian klik pointer & ketik keyboard **wajib dijalankan secara serial di sesi compositor terisolasi** (mis. nested/headless Sway `WLR_BACKENDS=headless`), tidak pernah menimpa layar kerja aktif manusia secara paralel.

---

## 2. Daftar Pekerja Agentic (21 Peran Inti dalam 5 Squad + 3 Watcher Lintas-OS)

### Squad A — Orkestrasi, Kontrak & Antrean Build (3 Agen)
| ID Peran | Tanggung Jawab | Mode Eksekusi |
|---|---|---|
| `architect-coordinator` | Memecah milestone sesuai [poc-evaluation-gates.md](/subpixel/docs/11-poc-evaluation-gates/), membagi file ownership, merge gate | Cloud / Read-Write |
| `pal-boundary-auditor` | Menjaga `subpixel-core` bebas dari dependensi OS/C FFI & tipe harness MCP | Cloud / Review |
| `build-queue-runner` | Menjalankan `cargo check/clippy/test` secara antre tunggal di Distrobox/host | **Serial Lock (Lokal/Remote)** |

### Squad B — Persepsi & Akuisisi Byte (5 Agen)
| ID Peran | Tanggung Jawab | Target Crate |
|---|---|---|
| `wayland-probe-agent` | `wl_registry` probe (`ext-image-copy-capture-v1`, `wlr-screencopy`, `export-dmabuf`) | `subpixel-backend-unix` |
| `buffer-linearizer-agent` | `wl_shm` `copy_with_damage` + eksperimen detiling DMA-BUF/GBM | `subpixel-backend-unix` |
| `tile-delta-agent` | Grid hashing 16×16 (`blake3`/`xxhash`), synthetic damage, scroll shift detector | `subpixel-core` |
| `byte-segmenter-agent` | Segmentasi luma/gradien untuk kotak UI, sel tabel padat, & batas teks | `subpixel-core` |
| `pipewire-x11-agent` | Fallback `ashpd` + `PipeWire` & `x11rb` (`XShm`/`XDamage`) | `subpixel-backend-unix` |

### Squad C — Grounding Struktural & USSG (4 Agen)
| ID Peran | Tanggung Jawab | Target Crate |
|---|---|---|
| `window-tree-agent` | `ext-foreign-toplevel-list` / `swayipc` / `EWMH` + `layer-shell` occlusion | `subpixel-backend-unix` |
| `atspi-agent` | Klien D-Bus `zbus` + `atspi`, lazy-init Chromium, timeout budget | `subpixel-backend-unix` |
| `coord-reconciler-agent` | Rekonsiliasi logical/physical DPI + cross-check kontur byte + confidence score | `subpixel-core` |
| `ussg-graph-agent` | Builder & diff inkremental USSG ringkas (<16 KB) | `subpixel-core` |

### Squad D — Aktuasi Input, Keamanan & Harness Bindings (4 Agen)
| ID Peran | Tanggung Jawab | Target Crate |
|---|---|---|
| `wayland-input-agent` | `zwlr_virtual_pointer_manager_v1` + `zwp_virtual_keyboard_manager_v1` + `xkbcommon` | `subpixel-backend-unix` |
| `input-fallback-agent` | `libei`/`reis` (`RemoteDesktop` portal), `/dev/uinput` (`EV_ABS`), `XTest` | `subpixel-backend-unix` |
| `safety-guardrails-agent` | *Protected Windows*, `SIGUSR1` kill-switch, clamping, rate-limit, HITL confirm, audit JSONL | `subpixel-core` / `subpixel-mcp` |
| `harness-binding-agent` | Adapter `subpixel-mcp` (`rmcp` `stdio` & *Streamable HTTP*) + kesiapan adapter CLI/Daemon | `subpixel-mcp` |

### Squad E — Closed-Loop Verification, Benchmark, Red-Team & JEPA (5 Agen)
| ID Peran | Tanggung Jawab | Mode Eksekusi |
|---|---|---|
| `core-unit-test-agent` | Unit test deterministik pada `LinearFrameSlice` sintetis (tanpa display server) | Antrean `build-queue-runner` |
| `headless-gui-e2e-agent` | Uji klik/ketik nyata pada app uji di *headless/nested* Sway & verifikasi `state_changed`/`no_effect`/`occluded` | **Serial Display Lock** |
| `perf-benchmark-agent` | Mengukur latensi capture, hashing (ms), pembentukan USSG, RAM, & ukuran JSON | **Serial Lock** |
| `security-redteam-agent` | Menguji bypass *Protected Window*, koordinat liar, spam event, & *prompt injection* di label AT-SPI2 | **Serial Display Lock** |
| `jepa-pipeline-agent` | Merekam trace transisi `(s_t, a_t, s_{t+1})` Fase 3 & melatih/evaluasi model UI-JEPA Fase 4 | Offload / Python + `ort`/`candle` |

### Watchers Lintas-OS (3 Agen Opsional)
- `windows-stub-agent` (`DXGI` + `IUIAutomation` + `SendInput` via `windows-rs`)
- `macos-stub-agent` (`ScreenCaptureKit` + `AXUIElement` + `CGEventPost`)
- `redox-stub-agent` (`orbital:` / `display:` / `inputd` + target check `x86_64-unknown-redox`)

---

## 3. Siklus Eksekusi *Closed-Loop*

```text
[1] architect-coordinator menetapkan target Gate & kontrak trait di subpixel-core
        │
        ▼ (paralel di isolated workspace/branch)
[2] Squad B, C, D mengimplementasikan modul & pal-boundary-auditor memeriksa batas core
        │
        ▼ (antrean serial tunggal)
[3] build-queue-runner: cargo check + clippy + core unit tests
    └─ Gagal ─► lapor error ke worker pemilik modul ─► kembali ke [2]
        │ Lulus
        ▼ (eksklusif pada nested/headless compositor)
[4] headless-gui-e2e-agent + perf-benchmark-agent + security-redteam-agent
    menguji skenario nyata + cek metrik poc-evaluation-gates.md
    └─ Gagal / regresi ─► buat temuan terstruktur ─► kembali ke [2]
        │ Lulus Gate
        ▼
[5] Merge ke main + jepa-pipeline-agent mengarsipkan trace dataset transisi
```

---

## 4. Contoh Implementasi Harness (Di Luar `main`)

Agar `main` tidak terikat pada satu CLI/harness agen tertentu, implementasi skrip *closed-loop* konkret disimpan per kontributor di `.openkb/PERSONAL/` atau orphan branch `openkb/<username>`:
- **Contoh Implementasi untuk Antigravity CLI (`agy`):** lihat orphan branch [`openkb/sandikodev`](https://github.com/sandikodev/subpixel/tree/openkb/sandikodev) (`agy-harness/workflows/closed_loop_gate.py`, `agy-harness/scripts/agy-closed-loop.sh`, `agy-harness/skills/subpixel-closed-loop/SKILL.md`).
