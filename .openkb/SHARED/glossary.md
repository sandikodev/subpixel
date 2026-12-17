# OpenKB Shared Glossary (`subpixel-mcp`)

Acuan ringkas istilah inti agar AI agent dan developer memakai terminologi yang tepat dan konsisten:

- **PAL (*Platform Abstraction Layer*):** 4 trait kontrak di `subpixel-core` (`FrameSource` wajib, `InputSink` wajib, `WindowTreeSource` opsional, `SemanticTreeSource` opsional).
- **Capability Auto-Probe (`probe_platform`):** Deteksi otomatis soket/registry/API OS saat startup tanpa config manual; hasil dipublikasikan di `CapabilityManifest` (`Full`, `VisualAndWindow`, `MinimalByteOnly`).
- **Graceful Degradation:** Kemampuan sistem tetap berjalan saat layer aksesibilitas/WM kosong dengan fallback `SingleRootSurface` + segmentasi byte-buffer + JEPA.
- **ByteFrameDelta:** Output layer 1 berisi `damage_rects`, `dirty_tiles` (hash 16×16), `candidate_boxes` (segmentasi luma/edge), dan handle patch linear `BGRA8`/`RGBA8`.
- **USSG (*Unified Screen Scene Graph*):** Graf UI terpadu hasil fusi `WindowTreeSource` + `SemanticTreeSource` + `ByteFrameDelta` + rekonsiliasi koordinat & occlusion.
- **UI-JEPA:** *Dual-Branch Encoder* (USSG + raw byte patch) + *Action-Conditioned Predictor* $P_\phi(s_t, a_t) \to \hat{s}_{t+1}$ untuk scoring kandidat dan deteksi *no-op/anomaly* pasca-aksi.
- **Engine vs Harness Socket:** Inti proyek adalah engine persepsi & aktuasi GUI (`subpixel-core` + `subpixel-jepa`), sementara MCP (`subpixel-mcp`) hanyalah salah satu adapter harness di atasnya.
- **Redox OS Orbital (`orbital:` / `display:` / `inputd`):** Stack grafis & input native Rust berbasis URL schemes di Redox OS (target portabilitas zero-C-FFI).
