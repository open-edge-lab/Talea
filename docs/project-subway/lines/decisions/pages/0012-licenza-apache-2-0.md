---
title: 0012-licenza-apache-2-0
date: 2026-12-26
deciders: [Andrea]
tags: [licenza, open-source]
status: accepted
links: { related: [roadmap/2026-12-25-fase-6-distribuzione-v1, decisions/0007-nome-talea, decisions/0013-versioni-preparate-da-github] }
---

# 0012 — Licenza Apache 2.0

## Context

Il codice è pubblico su GitHub e il progetto cerca contributi. Senza una licenza nessuno potrebbe usarlo
né modificarlo. L'utente era orientato su MIT o Apache.

## Decision

Apache 2.0 per tutto il progetto, con il testo in `LICENSE`.

## Alternatives considered

- **MIT**: più corta e più conosciuta, ma non dice nulla su brevetti, contributi e uso del nome.
- **MIT oppure Apache 2.0, a scelta di chi usa il codice**: è l'uso comune per le librerie Rust, per poterle
  unire a progetti con la GPL 2. Talea è un'applicazione e non ne ha bisogno.

## Consequences

- Chi contribuisce concede anche l'uso dei propri brevetti, e il contributo ha la stessa licenza senza altri
  documenti da firmare.
- La licenza non concede l'uso del nome Talea (decisione 0007).
- Le librerie usate dall'app hanno licenze compatibili: nessuna GPL. Una nuova dipendenza va controllata.
- Chi distribuisce l'app deve allegare le licenze di terzi, compresa la OFL del carattere: le raccoglie
  `scripts/release/licenses.ts` (decisione 0013).
