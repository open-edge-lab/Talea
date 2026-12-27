---
title: Riprendendo uno stash git riscrive AUTO_MERGE
date: 2026-12-27
categories: [software]
tags: [git, perdita-di-dati, concorrenza]
status: active
links: { related: [decisions/0016-operazioni-in-pausa-lette-dal-repository, decisions/0017-unioni-calcolate-prima, lessons/2026-12-26-un-operazione-fallita-non-e-sola, lessons/2026-12-26-le-correzioni-vanno-riviste] }
---

# Riprendendo uno stash git riscrive AUTO_MERGE

## Symptom

Un'unione è in pausa. L'utente risolve i conflitti, dal terminale riprende del lavoro con `git stash pop` e lo mette in
stage. Poi cambia idea e abbandona: il lavoro ripreso sparisce, e lo stash non c'è più.

Lo stesso se lo riprende mentre lavora un hook, e poi l'hook rifiuta tutto.

## Root cause

`.git/AUTO_MERGE` contiene il risultato dell'ultima unione di due versioni. Di solito è quella dell'operazione in corso,
e serve a distinguere ciò che ha portato lei da ciò che ha cambiato l'utente. Ma anche riprendere uno stash è un'unione:
git lo riscrive, e da lì in poi contiene tutti e due.

Resta anche dopo: senza un'operazione in corso, solo `git commit` lo toglie.

## How to recognize it in the future

Un file di stato di git usato come prova di chi ha fatto qualcosa. Prima di fidarsi conviene chiedersi quali altri
comandi lo scrivono.

## Fix

- **Il risultato dell'operazione si ricalcola da parte**, con `git merge-tree`, e si confronta con quello
  (`changes/paused/step.rs`). Non dipende da nessun file che altri possono riscrivere.
- Con le versioni che non sanno farlo restano le date. Quando si ferma, git scrive prima `AUTO_MERGE` e poi il file che
  annuncia la pausa (`MERGE_HEAD`, `CHERRY_PICK_HEAD`, `REVERT_HEAD`, `REBASE_HEAD`). Ci si fida solo se sono in
  quest'ordine, e se nel frattempo l'elenco degli stash non è cambiato: altrimenti `LastMerged::Doubtful`. Da sole le
  due date ingannano in tre casi: un hook lento, durante il quale torna uno stash; un rebase fermo fra un commit e
  l'altro; i riferimenti in tabelle (`reftable`), che non hanno date.
- Con `rebase.backend=apply` l'ordine è l'altro: git annuncia il commit prima di unirlo.
- Nel dubbio è dell'operazione solo ciò che si ritrova nel commit che applicava. Il resto è dell'utente.
- Rimediando a un comando fallito si guarda anche il numero degli stash: se è cambiato, `AUTO_MERGE` non vale.
- Un file che era già modificato prima di cominciare non è mai dell'operazione.

Le prove sono in `operations/tests/taken_back.rs` e `taken_back_paused.rs`.
