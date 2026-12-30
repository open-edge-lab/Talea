---
title: 0013-versioni-preparate-da-github
date: 2026-12-26
deciders: [Andrea]
tags: [distribuzione, sicurezza, github]
status: accepted
links: { related: [roadmap/2026-12-25-fase-6-distribuzione-v1, decisions/0012-licenza-apache-2-0] }
---

# 0013 — Le versioni si pubblicano da un tag

## Context

L'utente ha chiesto di pubblicare le versioni su GitHub già adesso, prima della fase di distribuzione. Servono pacchetti
per tre sistemi, e sul PC di sviluppo si possono preparare solo quelli per Windows.

## Decision

- Inviare un tag come `v0.1.0` avvia `.github/workflows/release.yml`: ripete tutti i controlli, prepara i
  pacchetti sui tre sistemi e pubblica la versione con le novità scritte in `CHANGELOG.md`.
- Il flusso si ferma se il tag non corrisponde alla versione scritta nel progetto.
- Ogni pacchetto porta con sé le licenze di terzi, raccolte da `scripts/release/licenses.ts`, che si ferma
  se di una libreria manca il testo.
- Accanto ai pacchetti ci sono le impronte (`SHA256SUMS.txt`) e un attestato di GitHub che dice da quale
  commit sono nati.
- Il flusso usa solo azioni ufficiali di GitHub, fissate a un commit preciso. Può scrivere nel repository
  soltanto il passo che pubblica.
- I pacchetti si compilano sempre da zero: una cache lasciata da un altro lavoro potrebbe essere alterata.
- Finché Talea è giovane, ogni versione è segnata come preliminare.

## Alternatives considered

- **Pacchetti preparati a mano**: solo per Windows, e chi li scarica deve fidarsi del PC di qualcuno.
- **`tauri-action`**: fa quasi tutto da sola, ma è codice di altri con il permesso di pubblicare.

## Consequences

- I pacchetti non sono firmati: Windows e macOS avvisano al primo avvio. Una firma richiede certificati a
  pagamento e si decide nella fase di distribuzione.
- L'app si identifica come `io.github.open-edge-lab.talea`: dopo la prima versione cambiarlo farebbe perdere
  a chi la usa le preferenze della finestra.
- I pacchetti Linux nascono in Debian 12, così funzionano anche su sistemi non recenti.
