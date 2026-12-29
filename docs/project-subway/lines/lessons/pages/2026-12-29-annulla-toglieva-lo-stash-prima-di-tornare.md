---
title: Annulla toglieva lo stash prima di sapere se era tornato indietro
date: 2026-12-29
categories: [software]
tags: [git, perdita-di-dati, windows, prove]
status: active
links: { related: [decisions/0015-annulla-con-copie-esatte, lessons/2026-12-26-git-risponde-zero-con-un-file-non-sostituito, lessons/2026-12-26-un-operazione-fallita-non-e-sola] }
---

# Annulla toglieva lo stash prima di sapere se era tornato indietro

## Symptom

Su Windows si annulla un cambio di branch mentre un altro programma tiene aperto un file che cambia fra i due commit.
Talea risponde giustamente che il file non si può scrivere, e resta dov'è. Ma lo stash con le modifiche dell'utente non
c'è più: né nella cartella né nell'elenco. Se l'operazione aveva creato un branch era sparito anche quello, e Annulla
non si poteva più ripetere.

## Root cause

Il ritorno è un elenco di passi: tornare al commit di prima, rimettere i file, eliminare lo stash, eliminare il branch.
Se un passo fallisce ci si ferma. Ma `git switch`, quando non riesce a sostituire un file aperto, lascia la versione
sbagliata, scrive un avviso e **risponde 0**. Che non era riuscito lo scopriva il controllo sulla cartella, alla fine di
tutti i passi: a quel punto lo stash era già stato eliminato.

Le prove di Annulla con un file aperto c'erano, e passavano. Tenevano però aperto un file con una modifica dell'utente:
allora il ritorno si ferma prima ancora di cominciare. Il difetto si vede solo con un file che cambia l'altro commit.

## How to recognize it in the future

Un elenco di passi di cui qualcuno controlla il risultato solo in fondo, e fra i passi ce n'è uno che elimina. O una
prova che ottiene l'errore giusto, ma da un controllo diverso da quello che si voleva provare.

## Fix

- I passi che eliminano qualcosa, o spostano un nome, hanno una risposta propria (`Inverse::is_final`) e si fanno solo
  dopo aver visto che i file sono tornati (`undo/going_back.rs`). Se uno di loro non riesce non si perde nulla: il passo
  resta nel registro, e annullando di nuovo si finisce.
- Le prove tengono aperto ogni volta un file che l'utente non ha toccato, con e senza modifiche rimaste nello stash
  (`operations/tests/undoing_held.rs`). Tolta la correzione, falliscono tutte.
