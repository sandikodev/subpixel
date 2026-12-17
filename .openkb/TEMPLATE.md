# Template OpenKB Kontributor & Tim

Gunakan template ini untuk membuat ruang kerja OpenKB Anda sendiri—baik secara lokal (`.openkb/PERSONAL/<username>/`) maupun publik di orphan branch (`openkb/<username>`).

---

## Opsi A — Ruang Kerja Lokal (Privat, Gitignored)

```bash
mkdir -p .openkb/PERSONAL/<username>/sessions
```

Buat file minimal:
- `.openkb/PERSONAL/<username>/profile.md` — OS/DE/WM/GPU Anda, preferensi coding, instruksi untuk AI agent.
- `.openkb/PERSONAL/<username>/evaluation-tracker.md` — checklist progres PoC di perangkat Anda.

---

## Opsi B — Orphan Branch `openkb/<username>` (Publik, Terpisah dari `main`)

Disarankan memakai `git worktree` agar working tree `main` Anda tidak terganggu:

```bash
# 1. Buat orphan branch lewat worktree sementara
git worktree add --orphan -b openkb/<username> ../subpixel-openkb-<username>
cd ../subpixel-openkb-<username>

# 2. Isi file OpenKB Anda (README.md, profile.md, evaluation-tracker.md, agent-workflow.md)
# 3. Commit dan push ke fork/origin
git add -A
git commit -m "openkb(<username>): initialize personal evaluation & agentic workflow"
git push -u origin openkb/<username>

# 4. Bersihkan worktree jika selesai mengedit
cd -
git worktree remove ../subpixel-openkb-<username>
```

---

## Template `profile.md`

```markdown
# OpenKB Profile — <username>

- **Environment:** <OS / Kernel / Compositor or DE / GPU>
- **Preferred Agent Harness:** <agy / opencode / claude / codex / custom>
- **Focus Area:** <Backend PAL / Byte Segmentation / JEPA / Red-Team / Docs>
- **Build & Test Rules:** <Misal: compile di container Distrobox, tes GUI di headless Sway>
```
