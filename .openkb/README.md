# OpenKB — `subpixel-mcp`

Direktori `.openkb/` mengikuti protokol **OpenKB (*Open Knowledge Base*)** — konvensi *directory-as-a-protocol* yang diinisiasi oleh `@sandikodev` sebagai jembatan konteks terstruktur antara **AI Agent** dan **Human Developer** langsung di dalam repositori.

---

## Struktur & Aturan Branch

```text
.openkb/
├── README.md                        # Penjelasan konvensi OpenKB di repo ini
├── TEMPLATE.md                      # Template setup personal & orphan branch
├── SHARED/                          # Tracked di branch `main` (konsensus bersama)
│   ├── glossary.md                  # Glosarium ringkas lintas lapisan
│   ├── references.md                # Peta cepat menuju docs/01..10
│   ├── decision-log.md              # Log keputusan arsitektur (ADR ringkas)
│   ├── poc-evaluation-gates.md      # Kriteria evaluasi & target metrik Fase 0–4
│   └── agentic-closed-loop.md       # Blueprint tim agentic closed-loop & constraint build
└── PERSONAL/                        # Gitignored di `main` (catatan lokal masing-masing)
    └── <username>/
```

---

## Dua Cara Mengelola Workflow & Evaluasi Pribadi/Tim

Setiap kontributor atau tim agen bebas memilih alur kerjanya sendiri tanpa bentrok satu sama lain:

1. **Lokal di `.openkb/PERSONAL/<username>/` (Privat, Tidak Di-commit ke `main`):**
   - Cocok untuk profil agen lokal, catatan eksperimen harian, konfigurasi mesin sendiri, atau log sesi debugging.
   - Folder `.openkb/PERSONAL/` otomatis diabaikan oleh `.gitignore`.
2. **Publik & Terisolasi di Orphan Branch `openkb/<username>`:**
   - Jika Anda ingin mempublikasikan catatan riset, *evaluation tracker*, atau *agentic workflow* versi Anda/tim Anda agar bisa dipelajari komunitas tanpa mengotori riwayat commit `main`, gunakan **orphan branch** bernama `openkb/<username>` (contoh: `openkb/sandikodev`).
   - Lihat panduan lengkapnya di [TEMPLATE.md](./TEMPLATE.md).
