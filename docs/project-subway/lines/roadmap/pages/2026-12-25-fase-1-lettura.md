---
title: Fase 1 — Lettura
proposed_date: 2026-12-25
target_date:
done_date:
priority: high
owner: Andrea
tags: [v1]
status: planned
links: { related: [] }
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

Valutare una conferma di fiducia per i repository sconosciuti: i filtri `clean` definiti in
`.git/config` vengono eseguiti anche da `git status`.
