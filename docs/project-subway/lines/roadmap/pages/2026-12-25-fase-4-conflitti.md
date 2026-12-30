---
title: Fase 4 — Conflitti
proposed_date: 2026-12-25
target_date:
done_date:
priority: medium
owner: Andrea
tags: [v1]
status: planned
links: { related: [decisions/0010-differenze-senza-editor, decisions/0016-operazioni-in-pausa-lette-dal-repository] }
---

# Fase 4 — Conflitti

## What

Editor dei conflitti a tre riquadri con risultato modificabile.

## Why

Evita di uscire da Talea nel momento più delicato di un merge.

## Acceptance criteria

- [ ] Un merge con conflitti si risolve tutto dentro Talea

## Notes / open questions

I dati vengono dagli stage 1, 2 e 3 dell'indice, non dai marcatori scritti nel file.

Da decidere, visto il 30 dicembre 2026 con Git 2.37.2 e 2.56.1: con `rebase.backend=apply` un rebase lavora con le
patch, e a saltare un commit è ancora `git`. Un file messo in stage dal terminale proprio in quell'istante sparisce, e
`git` non si può far rifiutare come con l'altro metodo. Talea può scegliere sempre `--merge` per i rebase che comincia
lei: resterebbero solo quelli cominciati dal terminale. Accanto, dei conflitti fra patch si sa meno: manca la versione
di partenza di alcuni file.
