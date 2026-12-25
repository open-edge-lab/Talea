---
title: 0011-tempo-reale-solo-mentre-si-guarda
date: 2026-12-25
deciders: [Andrea]
tags: [prestazioni, https, tauri]
status: accepted
links: { related: [roadmap/2026-12-25-fase-1-lettura, decisions/0005-accesso-con-link-monouso-senza-cookie, decisions/0008-lettura-sicura-dei-repository-non-fidati], enables: [features/2026-12-25-storia-riferimenti-e-differenze] }
---

# 0011 — Tempo reale, ma solo mentre si guarda

## Context

Un commit fatto dal terminale o un file salvato devono comparire da soli. Talea però deve restare
leggero: durante una compilazione cambiano migliaia di file al minuto.

## Decision

- Il motore osserva i file con `notify` solo mentre un'interfaccia mostra il repository. Con la
  pagina nascosta non osserva nulla, e al ritorno si rilegge tutto.
- Invia solo **avvisi**: sono cambiati i branch, i file o entrambi. L'interfaccia rilegge con le
  operazioni normali, una lettura alla volta.
- Le modifiche ravvicinate formano un avviso solo. Se i file continuano a cambiare gli avvisi si
  diradano fino a uno ogni 5 secondi. Quelli sui branch non aspettano.
- Il browser riceve gli avvisi da `/api/watch`, una risposta a flusso letta con `fetch`. La finestra
  li riceve su un canale di Tauri.

## Alternatives considered

- **Rileggere lo stato ogni pochi secondi**: lavoro continuo anche quando non succede nulla.
- **`EventSource`**: non può inviare l'intestazione `Authorization`, quindi il token finirebbe
  nell'indirizzo (decisione 0005).
- **Inviare i dati insieme all'avviso**: due strade per lo stesso contenuto, da tenere uguali.

## Consequences

- Su Linux ogni sottocartella osservata costa: si osservano solo i dati di `git`, e i file si
  rileggono quando la finestra torna attiva.
- Una cartella di rete può non inviare avvisi. Restano la rilettura al ritorno sulla finestra e il
  comando Aggiorna.
- La configurazione si rilegge ancora a ogni stato, circa 35 ms. Ricordarla sarebbe rischioso: può
  cambiare con il branch (`includeIf.onbranch`) o attraverso un file che un checkout sostituisce, e
  un filtro nuovo sfuggirebbe alla decisione 0008.
