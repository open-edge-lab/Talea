---
title: Rimediando a un'operazione fallita si perdeva ciò che l'utente aveva scritto intanto
date: 2026-12-26
categories: [software]
tags: [git, perdita-di-dati, concorrenza]
status: active
links: { related: [decisions/0015-annulla-con-copie-esatte, decisions/0016-operazioni-in-pausa-lette-dal-repository, lessons/2026-12-26-le-correzioni-vanno-riviste, lessons/2026-12-27-un-file-salvato-mentre-lo-si-mette-da-parte, lessons/2026-12-27-riprendendo-uno-stash-git-riscrive-auto-merge, lessons/2026-12-29-annulla-toglieva-lo-stash-prima-di-tornare, lessons/2026-12-31-fra-un-controllo-e-il-comando-ci-sta-un-rebase] }
---

# Rimediando a un'operazione fallita si perdeva ciò che l'utente aveva scritto intanto

## Symptom

Un hook rifiuta un'unione dopo due minuti di prove. Talea rimette tutto com'era, compreso un file che l'utente
aveva salvato nel frattempo e che con l'unione non c'entrava.

## Root cause

1. Hook, firme e controlli durano minuti, e nell'editor si continua a lavorare.
2. Il rimedio riportava allo stage ogni file diverso da prima, supponendo che lo avesse scritto git.
3. Lo stesso valeva durante una pausa: saltando un commit o abbandonando, le modifiche dell'utente a file
   dell'operazione se ne andavano con le altre.
4. La prima correzione guardava ancora il momento: "è in stage, quindi lo ha messo git". Ma anche un editor mette in
   stage ciò che si salva.

## How to recognize it in the future

Un ritorno indietro che decide in base a "che cosa è cambiato", e non a "chi lo ha cambiato".

## Fix

Chi ha scritto un file lo dicono il nome e il contenuto: il nome è fra quelli che l'operazione porta, e il contenuto è
quello di uno dei commit in arrivo, o del risultato che `git` ricorda.

Che `git` conosca un contenuto da solo non basta. Lo si credeva fino al 27 dicembre, e per lo stage si guardava se `git`
ne avesse registrato le cartelle: ma le registra anche un commit dell'utente che un hook ha rifiutato.

- Le regole stanno in un file solo, `talea-git/src/authorship.rs`. Le usano `changes/half_written.rs`, le copie esatte e
  Annulla.
- Nel dubbio il file resta dov'è, o va nel cestino.
- Durante una pausa `AUTO_MERGE` contiene il risultato di `git`: `changes/paused/own_changes.rs` ci riconosce ciò che ha
  cambiato l'utente. Ma non sempre è ancora il suo:
  [lo riscrive anche `git stash pop`](2026-12-27-riprendendo-uno-stash-git-riscrive-auto-merge.md).
- Data e dimensione (`talea-git/src/stamps.rs`) si ricontrollano un attimo prima di sostituire ogni file.
- L'utente può toccare anche lo stash di Talea: `git stash drop` toglie il più recente, e lui non sa che è quello. Se
  non c'è più, e le modifiche non sono nella cartella identiche, torna fra gli altri (`Parked::is_taken_back`).
