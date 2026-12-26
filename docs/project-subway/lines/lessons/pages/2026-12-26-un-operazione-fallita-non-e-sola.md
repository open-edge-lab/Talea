---
title: Rimediando a un'operazione fallita si perdeva ciò che l'utente aveva scritto intanto
date: 2026-12-26
categories: [software]
tags: [git, perdita-di-dati, concorrenza]
status: active
links: { related: [decisions/0015-annulla-con-copie-esatte, decisions/0016-operazioni-in-pausa-lette-dal-repository, lessons/2026-12-26-le-correzioni-vanno-riviste] }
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

Chi ha scritto un file lo dice il contenuto. Prima di scriverlo `git` ce l'ha già fra i suoi oggetti, anche se unisce
due versioni; ciò che un programma ha appena salvato no. Per lo stage vale lo stesso: `git` registra le cartelle di
quello che calcola lui, `git add` no.

- Le regole stanno in un file solo, `talea-git/src/authorship.rs`. Le usano `changes/half_written.rs`, le copie esatte e
  Annulla.
- Nel dubbio il file resta dov'è, o va nel cestino.
- Durante una pausa `AUTO_MERGE` contiene il risultato di `git`: `changes/paused/own_changes.rs` ci riconosce ciò che ha
  cambiato l'utente.
- Data e dimensione (`talea-git/src/stamps.rs`) si ricontrollano un attimo prima di sostituire ogni file.
