---
title: Una copia dello stage può non accorgersi di un file appena salvato
date: 2026-12-29
categories: [software]
tags: [git, perdita-di-dati, prestazioni]
status: active
links: { related: [lessons/2026-12-26-uno-stash-non-contiene-tutto, lessons/2026-12-27-un-file-salvato-mentre-lo-si-mette-da-parte, decisions/0019-un-pull-toglie-solo-cio-che-intralcia] }
---

# Una copia dello stage può non accorgersi di un file appena salvato

## Symptom

Per creare uno stash più in fretta si parte da una copia di `.git/index` invece che da `git read-tree HEAD`: mezzo
secondo in meno con 5.000 file. Una modifica che lascia uguali dimensioni e data può però mancare dallo stash. E un file
con `assume-unchanged` manca sempre: `git update-index` risponde che è andata bene, e non lo guarda nemmeno.

## Root cause

Lo stage ricorda di ogni file dimensioni e data, e se coincidono git non lo rilegge. Per non sbagliare con un file
salvato nello stesso istante confronta la data del file con quella **dello stage**: se il file non è più vecchio, lo
rilegge comunque. Una copia ha la data di adesso, quindi per lei nessun file è sospetto.

## How to recognize it in the future

Un `GIT_INDEX_FILE` che punta a una copia, seguito da un comando che decide da solo quali file rileggere.

## Fix

- I file da registrare prima si tolgono dalla copia (`update-index --force-remove`), poi si aggiungono di nuovo: così si
  rileggono sempre, qualunque cosa la copia ne ricordasse (`talea-git/src/stash/create/trees.rs`).
- Una seconda copia, che non si tocca, dice se lo stage è davvero come l'ultimo commit. Se nel frattempo l'utente ci ha
  messo altro si torna alla strada lenta.
- La prova confronta ciò che lo stash registra in dieci situazioni: `tests/real_git/stashing.rs`.

Un'altra cosa da ricordare: togliendo `git reset` quando non serve sono cambiate quattro prove sui file salvati
"proprio in quel momento". Agivano da un hook che parte quando git scrive lo stage, e quel passo non c'era più. Il
momento preciso si sceglie con i guasti voluti (`talea-git/src/faults.rs`), non con un hook che per caso cade lì.
