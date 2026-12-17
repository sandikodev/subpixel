# OpenKB — `sandikodev` (`openkb/sandikodev`)

Ini adalah **orphan branch** pribadi milik `@sandikodev` untuk repositori [`subpixel`](https://github.com/sandikodev/subpixel) sesuai konvensi **OpenKB** (*directory-as-a-protocol*).

Riwayat commit di branch ini terpisah total dari branch `main` agar seluruh acuan kerja pribadi, evaluasi bertahap di workstation `enigma`, serta skrip implementasi workflow `agy` (*Antigravity CLI*) dapat berevolusi bebas tanpa memaksakan satu harness agen ke branch `main`.

## Isi Branch Ini

- [profile.md](./profile.md) — Profil workstation referensi (`enigma`), preferensi harness agen, dan batasan build (`Distrobox`).
- [evaluation-tracker.md](./evaluation-tracker.md) — Pelacak evaluasi bertahap PoC Fase 0–4 sesuai gate di `.openkb/SHARED/poc-evaluation-gates.md` pada `main`.
- [agent-workflow.md](./agent-workflow.md) — Acuan eksekusi workflow multi-agen *closed-loop* yang disesuaikan dengan keterbatasan resource `enigma`.
- [`agy-harness/`](./agy-harness/workflows/README.md) — Implementasi runnable *closed-loop* khusus **Antigravity CLI (`agy`)** (`workflows/closed_loop_gate.py`, `scripts/agy-closed-loop.sh`, `skills/subpixel-closed-loop/SKILL.md`).

## Cara Mount Lokal di `main` (Tanpa Mengotori `main`)

```bash
git worktree add .openkb/PERSONAL/sandikodev openkb/sandikodev
# Opsional: pasang skill ke custom skills agy global
ln -s /home/dev/projects/personal/subpixel/.openkb/PERSONAL/sandikodev/agy-harness/skills/subpixel-closed-loop \
  ~/.gemini/antigravity-cli/custom/skills/subpixel-closed-loop
```
