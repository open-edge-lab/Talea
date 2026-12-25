---
title: Fase 2 — Modifiche locali
proposed_date: 2026-12-25
target_date:
done_date:
priority: high
owner: Andrea
tags: [v1]
status: planned
links: { related: [decisions/0002-git-installato-come-motore] }
---

# Fase 2 — Modifiche locali

## What

Stage per file, blocco e riga, commit, branch, tag, stash, merge, rebase semplice, cherry-pick,
revert, reset, worktree, Annulla.

## Why

Rende Talea utilizzabile ogni giorno sui repository locali.

## Acceptance criteria

- [ ] Ogni operazione provata su repository veri
- [ ] Ogni operazione riesce, torna allo stato precedente o resta in pausa per conflitti
- [ ] Nei conflitti si sceglie una versione o si apre un editor esterno

## Notes / open questions

Revisione obbligatoria degli stati di merge e rebase con `state-machine-auditor`.
