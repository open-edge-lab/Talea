---
title: Uno stash non contiene sempre tutto ciò che si è messo da parte
date: 2026-12-26
categories: [software]
tags: [git, perdita-di-dati]
status: active
links: { related: [decisions/0015-annulla-con-copie-esatte, decisions/0016-operazioni-in-pausa-lette-dal-repository, lessons/2026-12-27-un-unione-rifiutata-cancella-dei-file, lessons/2026-12-29-una-copia-dello-stage-non-vede-un-file-appena-salvato] }
---

# Uno stash non contiene sempre tutto ciò che si è messo da parte

## Symptom

Dopo aver ripreso delle modifiche messe da parte manca qualcosa, e lo stash non c'è più: i risultati di un
notebook, una versione che era in stage, un intero file.

## Root cause

Tre cause diverse, con lo stesso effetto:

1. **Filtri che non si invertono.** Uno stash contiene i file dopo i filtri: `nbstripout` toglie i risultati, e
   non c'è modo di riaverli.
2. **Due versioni dello stesso file.** Se `git stash apply --index` non riesce si riprova senza: torna la
   versione del file, non quella che era in stage.
3. **Sparse checkout.** Se un file fuori dalle cartelle scelte è sul disco, `git stash apply` lo toglie proprio
   mentre dovrebbe rimetterlo, e risponde 0.

## How to recognize it in the future

Uno stash eliminato subito dopo `apply` senza aver confrontato i file.

## Fix

- Prima di eliminarlo Talea controlla che ogni file sia tornato, e rimette i byte esatti dove l'operazione non
  c'entra (`changes/stash.rs`). Se la versione in stage non può tornare, lo stash resta e lo si dice.
- Le copie esatte si ricordano finché Talea è aperta (`changes/exact_copies.rs`). Dopo, un notebook ripreso da
  uno stash torna senza risultati, come con il solo git: dalla 0.4.0 la versione intera è però nel cestino.
