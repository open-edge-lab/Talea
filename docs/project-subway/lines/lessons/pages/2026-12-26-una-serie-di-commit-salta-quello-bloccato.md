---
title: Continuando una serie di cherry-pick git salta il commit che si era fermato
date: 2026-12-26
categories: [software]
tags: [git, perdita-di-dati]
status: active
links: { related: [decisions/0016-operazioni-in-pausa-lette-dal-repository, lessons/2026-12-30-git-toglie-le-righe-con-il-cancelletto] }
---

# Continuando una serie di cherry-pick git salta il commit che si era fermato

## Symptom

`git cherry-pick a b c` si ferma su `b` perché un file nuovo è d'intralcio. Spostato il file, `git cherry-pick
--continue` riesce, ma nel branch ci sono solo `a` e `c`.

## Root cause

`--continue` dà per concluso il primo commit dell'elenco (`.git/sequencer/todo`) e riparte dal secondo. È
giusto dopo un conflitto risolto, ma non quando il commit non è nemmeno cominciato, e `git` non distingue i due
casi. Succede con la 2.37.2 e con la 2.56.1.

## How to recognize it in the future

C'è `.git/sequencer` ma manca `CHERRY_PICK_HEAD` (o `REVERT_HEAD`), e `HEAD` è ancora il commit scritto in
`sequencer/abort-safety`.

## Fix

In quello stato `talea-git/src/series.rs` scrive due volte la prima riga dell'elenco, prima di continuare: `git`
toglie la prima copia e applica la seconda.
