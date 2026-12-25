---
title: Fase 1 — Lettura
proposed_date: 2026-12-25
target_date:
done_date:
priority: high
owner: Andrea
tags: [v1]
status: planned
links: { related: [decisions/0008-lettura-sicura-dei-repository-non-fidati] }
---

# Fase 1 — Lettura

## What

Grafo dei commit, pannello dei riferimenti, dettaglio del commit, diff, filtri, aggiornamento in
tempo reale.

## Why

È il cuore di un client in stile GitKraken e la parte in cui leggerezza e velocità si vedono.

## Acceptance criteria

- [ ] Prototipo della schermata principale approvato prima di scrivere la UI
- [ ] Un repository da 13.600 commit appare in meno di 1 s e scorre fluido
- [ ] Filtri per testo, autore, SHA, data, percorso e branch; branch nascosti o isolati

## Notes / open questions

- Permettere di dichiarare fidato un repository, per riattivare i suoi filtri e il download degli
  oggetti mancanti (vedi decisione 0008).
- Evitare di rileggere la configurazione a ogni stato: basta quando cambia.
- Mostrare solo le righe visibili anche negli elenchi di file: oggi vengono disegnate tutte e un
  repository può averne migliaia di modificati.
- Diff e log vanno letti con `--no-textconv` e `--no-ext-diff`: altrimenti partono programmi
  indicati dal repository.
- `git diff` riscrive l'indice da solo: usare `diff-files` e `diff-index`, oppure
  `diff.autoRefreshIndex=false`.
