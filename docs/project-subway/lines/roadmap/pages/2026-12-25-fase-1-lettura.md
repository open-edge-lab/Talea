---
title: Fase 1 — Lettura
proposed_date: 2026-12-25
target_date:
done_date: 2026-12-26
priority: high
owner: Andrea
tags: [v1]
status: done
links: { related: [decisions/0008-lettura-sicura-dei-repository-non-fidati, decisions/0009-storia-letta-una-volta-e-tenuta-in-memoria, decisions/0010-differenze-senza-editor, decisions/0011-tempo-reale-solo-mentre-si-guarda], implemented_by: [features/2026-12-25-storia-riferimenti-e-differenze] }
---

# Fase 1 — Lettura

## What

Grafo dei commit, pannello dei riferimenti, dettaglio del commit, diff, filtri, aggiornamento in
tempo reale.

## Why

È il cuore di un client in stile GitKraken e la parte in cui leggerezza e velocità si vedono.

## Acceptance criteria

- [x] Prototipo della schermata principale approvato prima di scrivere la UI
- [x] Un repository da 13.600 commit appare in meno di 1 s e scorre fluido
- [x] Filtri per testo, autore, SHA, data, percorso e branch; branch nascosti o isolati
- [x] Un commit fatto da terminale compare da solo
- [x] Si può dichiarare fidato un repository, per riattivare i suoi filtri

## Notes / open questions

- La configurazione si rilegge ancora a ogni stato: ricordarla non è sicuro (decisione 0011).
- Nei cloni parziali il download degli oggetti mancanti resta vietato anche dopo la fiducia: servirà
  la rete, quindi la Fase 3.
