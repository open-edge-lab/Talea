---
title: 0009-storia-letta-una-volta-e-tenuta-in-memoria
date: 2026-12-25
deciders: [Andrea]
tags: [git, prestazioni, grafo]
status: accepted
links: { related: [roadmap/2026-12-25-fase-1-lettura, decisions/0002-git-installato-come-motore, decisions/0003-ogni-funzione-e-una-operazione], enables: [features/2026-12-25-storia-riferimenti-e-differenze] }
---

# 0009 — La storia si legge una volta e resta in memoria

## Context

Il grafo deve comparire subito anche con molte migliaia di commit. Per disegnare una riga bisogna
sapere quali linee la attraversano, quindi conoscere tutte quelle sopra.

Misure su `xllama.cpp`, 13.598 commit: `git` consegna i primi 500 in 90 ms e tutti in 0,5 s. Nel suo
ordine veloce un genitore può precedere un figlio, se gli orologi erano sbagliati: qui succede una
volta.

## Decision

- Si legge con `git rev-list`, a flusso. Le prime righe compaiono mentre il resto arriva.
- Alla fine il motore riordina i commit in memoria, con il figlio sempre sopra il genitore. Se
  l'ordine cambia, cambia il numero di **revisione** e l'interfaccia richiede le righe.
- Quando un branch si sposta si leggono solo i commit nuovi: quelli già letti non cambiano mai.
- Isolare, nascondere e cercare sono **viste** della stessa storia, descritte a ogni richiesta.
  Nessuno stato da tenere allineato fra interfaccia e motore.
- L'interfaccia chiede solo le righe sullo schermo.
- All'apertura vengono prima riferimenti e righe, poi lo stato dei file. Se partono insieme, i processi di
  `git` si rallentano a vicenda: le prime righe arrivavano in 324 ms invece di 245. I riferimenti letti
  per la storia si riusano con `refs.known`, senza chiederli una seconda volta.

`rev-list` e non `log`: ignora le impostazioni `log.*`, che possono avviare un programma per
verificare le firme (decisione 0008).

## Alternatives considered

- **`git log --topo-order`**: ordine già corretto, ma la prima riga arriva dopo tutta la lettura.
- **Una pagina alla volta con `--skip`**: ogni pagina rilegge le precedenti, e le corsie dipendono
  comunque da tutte le righe sopra.
- **Un indice su disco**: velocizzerebbe solo la seconda apertura, al prezzo di un dato in più da
  tenere aggiornato.

## Consequences

- La memoria cresce con il numero di commit: i valori sono in `docs/measurements.md`.
- Oltre la sessantaquattresima corsia le linee non si conservano: non si vedrebbero, e diecimila
  branch abbandonati occupavano 800 MB.
- Se la lettura fallisce a metà, le righe già arrivate restano e si riprova solo con Aggiorna o alla
  prossima novità.
- Il filtro per percorso chiede a `git` quali commit cambiano un file: circa un secondo la prima
  volta, poi la risposta si conserva finché i riferimenti non cambiano.
- Oltre 600.000 commit l'elenco supera l'altezza massima di una pagina nei browser: servirà una barra
  di scorrimento propria.
