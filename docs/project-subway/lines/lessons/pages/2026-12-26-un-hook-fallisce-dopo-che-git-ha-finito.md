---
title: Un hook che fallisce alla fine fa sembrare fallito un comando riuscito
date: 2026-12-26
categories: [software]
tags: [git, hook]
status: active
links: { related: [decisions/0015-annulla-con-copie-esatte, lessons/2026-12-26-git-risponde-zero-con-un-file-non-sostituito] }
---

# Un hook che fallisce alla fine fa sembrare fallito un comando riuscito

## Symptom

In un repository con un `post-checkout` che risponde con un errore, per esempio perché manca la rete, Talea
diceva di non poter cambiare branch, aprire una cartella collegata o scartare un file. Dal terminale funziona.

## Root cause

1. `git switch`, `git worktree add` e anche `git restore` avviano `post-checkout` a lavoro finito.
2. Il loro codice di uscita diventa quello dell'hook, senza una riga di git che lo spieghi.
3. Talea lo leggeva come un fallimento e rimetteva tutto com'era.

## How to recognize it in the future

Un codice diverso da zero senza nessuno dei messaggi noti di git, e il repository già come lo si voleva.

## Fix

Com'è andata lo dice il repository: il branch su cui ci si trova, la cartella che esiste, i file uguali allo
stage (`switching.rs`, `linked_folders.rs`, `discard.rs` in `talea-git`). Vale anche al contrario: un hook può
scrivere le stesse parole con cui git dice di non essere riuscito.
