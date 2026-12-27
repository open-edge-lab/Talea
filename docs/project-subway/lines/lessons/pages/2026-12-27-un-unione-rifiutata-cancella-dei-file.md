---
title: Con Git recente un'unione che non parte può cancellare dei file
date: 2026-12-27
categories: [software]
tags: [git, perdita-di-dati]
status: active
links: { related: [decisions/0015-annulla-con-copie-esatte, decisions/0016-operazioni-in-pausa-lette-dal-repository, lessons/2026-12-26-uno-stash-non-contiene-tutto, lessons/2026-12-26-git-sovrascrive-i-file-ignorati] }
---

# Con Git recente un'unione che non parte può cancellare dei file

## Symptom

`git merge` si rifiuta ("Your local changes would be overwritten") e il branch resta dov'era, ma del lavoro è sparito:

- i file nuovi in una cartella che ha preso il posto di un file registrato;
- le modifiche a un file nascosto con `git update-index --assume-unchanged`.

Provato con la 2.56.1. Con la 2.37.2 non succede.

## Root cause

Le versioni recenti salvano le modifiche con `git stash create` prima di provare, e se l'unione non riesce tornano
indietro con `reset --hard` e riprendono lo stash. Ciò che uno stash non contiene non torna. Lo stesso succede quando
l'unione si ferma a metà, per esempio per un file aperto in un altro programma.

`git merge --ff-only`, `rebase`, `cherry-pick`, `revert`, `switch` e `reset --keep` si rifiutano senza toccare nulla.

## How to recognize it in the future

Il codice di uscita di `git merge` è 2, e fra gli errori c'è `Merge with strategy ort failed.`. Un rifiuto innocuo
risponde 128, oppure 1.

## Fix

`talea-app/src/changes/merge_obstacles.rs`:

- Talea cerca da sé le modifiche per cui `git` si rifiuterebbe, e in quel caso non lo avvia nemmeno;
- quando lo avvia tiene una copia delle modifiche che restano nella cartella, comprese quelle nascoste: se l'unione non
  riesce le riscrive.

Un file nascosto a `git` non si può mettere da parte: se un'operazione dovrebbe cambiarlo, Talea lo nomina e si ferma.
Le prove stanno in `operations/tests/refused_merges.rs`.
