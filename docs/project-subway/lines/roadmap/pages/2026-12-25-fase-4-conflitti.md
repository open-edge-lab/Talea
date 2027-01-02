---
title: Fase 4 — Lingua dell'interfaccia e conflitti
proposed_date: 2026-12-25
target_date:
done_date:
priority: medium
owner: Andrea
tags: [v1]
status: in-progress
links: { related: [decisions/0010-differenze-senza-editor, decisions/0016-operazioni-in-pausa-lette-dal-repository, decisions/0025-l-interfaccia-parte-in-inglese, decisions/0026-i-conflitti-si-compongono-dalle-versioni-nello-stage], implemented_by: [features/2026-12-31-editor-dei-conflitti] }
---

# Fase 4 — Lingua dell'interfaccia e conflitti

## What

- **Lingua**: Talea parte in inglese, e la lingua si sceglie nelle impostazioni.
- **Editor dei conflitti**: le due versioni affiancate, con sotto il risultato, che si può anche scrivere.

## Why

La lingua l'ha chiesta l'utente il 31 dicembre 2026, approvando il piano della fase. L'editor evita di uscire da Talea
nel momento più delicato di un'unione.

## Acceptance criteria

- [x] Su un PC in italiano Talea si apre in inglese. Scelto l'italiano cambia subito, e al riavvio è ancora in italiano
- [x] Un'unione, un rebase, uno stash e un pull con conflitti si concludono dentro Talea
- [x] Il risultato riletto da `git` è identico a ciò che si vede, fine riga e codifica compresi
- [x] Un file salvato da un altro programma mentre si sceglie non viene mai sostituito
- [x] Un conflitto di 2.000 righe si apre entro 200 ms

## Notes / open questions

Un conflitto di 2.000 righe si apre in 164-191 ms. Con lo stile `diff3`, o con delle righe uguali dentro uno scontro, si
superano i 200: vedi le [misure](../../../../measurements.md).

I dati vengono dagli stage 1, 2 e 3 dell'indice, non dai marcatori scritti nel file.

Approvato il 31 dicembre 2026: i rebase cominciati da Talea usano sempre `--merge`. Con `rebase.backend=apply` un rebase
lavora con le patch, e a saltare un commit è ancora `git`: un file messo in stage dal terminale proprio in quell'istante
sparisce, e `git` non si può far rifiutare come con l'altro metodo. Dei conflitti fra patch si sa anche meno, perché
manca la versione di partenza di alcuni file. Restano così solo i rebase cominciati dal terminale.
